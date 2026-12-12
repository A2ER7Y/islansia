//! Adaptateur natif KDE Plasma / KWin par sous-processus `gdbus`.
//!
//! API RÉELLE confirmée le 2026-11-14 par introspection LECTURE SEULE du bus de
//! session de l'utilisateur (KWin 6.7.5, Fedora 44) et par la source amont v6.7.5
//! (`src/dbusinterface.h`, `src/dbusinterface.cpp`, `src/virtualdesktopsdbustypes.h`
//! — voir docs/VALIDATION.md passe 34) :
//!
//! - propriété `desktops` : a(iss) déclarée, VALEUR réellement retournée =
//!   `[(position:u32, id(uuid):s, name:s), …]` (amont : `DBusDesktopDataStruct`).
//!   Le nom et l'identifiant viennent du MÊME enregistrement struct : aucune
//!   association par index entre réponses distinctes, aucun split de chaîne.
//! - propriété `current` : `s` (uuid du bureau courant, readwrite). La bascule
//!   native se fait par `Properties.Set current` — l'interface réelle n'a AUCUNE
//!   méthode `SetCurrentDesktop` (méthodes confirmées : `createDesktop`,
//!   `setDesktopName`, `removeDesktop`).
//! - les noms supposés par l'ancien code (`virtualDesktops`, `desktopNames`,
//!   `currentDesktop`, objets `/VirtualDesktopManager/Desktops/<n>`) n'existent
//!   PAS dans cette version : `UnknownProperty` / `UnknownObject` capturés verbatim.
//!
//! Seule la lecture des bureaux et la bascule `current` sont implémentées ; la
//! suspension/restauration des panneaux reste explicitement refusée tant que le
//! travail dédié n'est pas entrepris (feuille de route P2-15 / axe P1).

use crate::adapter::{CompositorAdapter, CompositorSnapshot, SuspensionToken, Workspace};
use crate::capability::{Capability, CapabilitySet, CapabilityState, CompositorKind, SupportLevel};
use crate::{IslansiaError, Result};
use std::process::Output;
use std::sync::Arc;

/// Abstraction du lanceur de commandes D-Bus. Permet d’injecter un mock dans les
/// tests unitaires sans session KWin réelle.
pub trait DbusRunner: std::fmt::Debug + Send + Sync {
    fn run(&self, args: &[&str]) -> Result<Output>;
}

/// Lanceur réel utilisant `gdbus`.
#[derive(Debug, Clone)]
pub struct GdbusRunner;

impl DbusRunner for GdbusRunner {
    fn run(&self, args: &[&str]) -> Result<Output> {
        Ok(std::process::Command::new("gdbus").args(args).output()?)
    }
}

/// Adaptateur natif partiel pour KDE Plasma / KWin.
#[derive(Debug, Clone)]
pub struct KwinAdapter {
    capabilities: CapabilitySet,
    runner: Arc<dyn DbusRunner>,
}

impl KwinAdapter {
    /// Construit un adaptateur avec le lanceur `gdbus` reel et sonde KWin.
    pub fn new() -> Self {
        Self::with_runner(Arc::new(GdbusRunner))
    }

    /// Construit un adaptateur avec un lanceur injecte. Utile pour les tests.
    pub fn with_runner(runner: Arc<dyn DbusRunner>) -> Self {
        let mut capabilities = CapabilitySet::unknown(
            CompositorKind::KdePlasma,
            SupportLevel::ImplementedUnvalidated,
        );
        // KDE dispose d’une autorité native de réglages (System Settings).
        capabilities.set(Capability::NativeSettings, CapabilityState::Available);
        if Self::probe_workspaces(&runner).is_ok() {
            capabilities.set(Capability::Workspaces, CapabilityState::Available);
        }
        Self {
            capabilities,
            runner,
        }
    }

    /// Réfait une sonde sans muter l'adaptateur (retourne une snapshot fraêche).
    pub fn probe(&self) -> Result<CompositorSnapshot> {
        self.snapshot()
    }

    fn unsupported(&self, capability: &str) -> IslansiaError {
        IslansiaError::Unsupported {
            compositor: self.kind().as_str(),
            capability: capability.to_owned(),
        }
    }

    fn probe_workspaces(runner: &Arc<dyn DbusRunner>) -> Result<Vec<Workspace>> {
        // API réelle 6.x : un seul appel renvoie (position, uuid, nom) par bureau.
        let desktops =
            Self::call_get_property(runner, "org.kde.KWin.VirtualDesktopManager", "desktops")?;
        let current =
            Self::call_get_property(runner, "org.kde.KWin.VirtualDesktopManager", "current")
                .unwrap_or_default();
        let entries = parse_desktops_list(&desktops).ok_or_else(|| {
            IslansiaError::InvalidState("reponse D-Bus des bureaux invalide".to_owned())
        })?;
        // Un appel `current` qui échoue est toléré (aucun bureau marqué actif) ;
        // en revanche une réponse PRÉSENTE mais malformée est refusée (fail-closed).
        let current_uuid = if current.is_empty() {
            None
        } else {
            Some(parse_current(&current).ok_or_else(|| {
                IslansiaError::InvalidState("reponse D-Bus du bureau courant invalide".to_owned())
            })?)
        };
        Ok(entries
            .into_iter()
            .map(|entry| Workspace {
                active: Some(entry.id.as_str()) == current_uuid.as_deref(),
                id: entry.id,
                name: entry.name,
                output: None,
            })
            .collect())
    }

    fn call_get_property(
        runner: &Arc<dyn DbusRunner>,
        interface: &str,
        property: &str,
    ) -> Result<String> {
        let output = runner.run(&[
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
            "/VirtualDesktopManager",
            "--method",
            "org.freedesktop.DBus.Properties.Get",
            interface,
            property,
        ])?;
        if !output.status.success() {
            return Err(IslansiaError::InvalidState(format!(
                "gdbus a echoue pour {property}: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

impl Default for KwinAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositorAdapter for KwinAdapter {
    fn kind(&self) -> CompositorKind {
        CompositorKind::KdePlasma
    }

    fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }

    fn snapshot(&self) -> Result<CompositorSnapshot> {
        let workspaces = Self::probe_workspaces(&self.runner).unwrap_or_default();
        Ok(CompositorSnapshot {
            compositor: CompositorKind::KdePlasma,
            version: None,
            workspaces,
            native_surfaces: vec![],
        })
    }

    fn suspend_native_surfaces(&mut self) -> Result<SuspensionToken> {
        Err(self.unsupported("config_suspend_restore"))
    }

    fn restore_native_surfaces(&mut self, _token: &SuspensionToken) -> Result<()> {
        Err(self.unsupported("config_suspend_restore"))
    }

    fn workspaces(&self) -> Result<Vec<Workspace>> {
        self.capabilities.require(Capability::Workspaces)?;
        Self::probe_workspaces(&self.runner)
    }

    fn focus_workspace(&mut self, id: &str) -> Result<()> {
        self.capabilities.require(Capability::Workspaces)?;
        if !est_identifiant_bureau_valide(id) {
            return Err(IslansiaError::InvalidConfig(
                "identifiant de workspace invalide".to_owned(),
            ));
        }
        // API réelle 6.x : la bascule = écriture de la propriété `current` (uuid).
        // Le paramètre variante de gdbus exige la forme GVariant explicite
        // `<"uuid">` — mesuré sur bus privé (sonde passe 34) : l'uuid brut et
        // `'uuid'` sont refusés par le parseur client (« Erreur d'analyse du
        // paramètre 3 de type v ») avant même d'atteindre le daemon.
        let valeur = format!("<\"{id}\">");
        let output = self.runner.run(&[
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
            "/VirtualDesktopManager",
            "--method",
            "org.freedesktop.DBus.Properties.Set",
            "org.kde.KWin.VirtualDesktopManager",
            "current",
            valeur.as_str(),
        ])?;
        if !output.status.success() {
            return Err(IslansiaError::InvalidState(format!(
                "KWin n’a pas pu activer le bureau {id}: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(())
    }
}

/// Un enregistrement de la propriété réelle `desktops` : position, identifiant
/// (uuid) et nom viennent du MÊME tuple — plus aucune association par index.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DesktopEntry {
    position: i64,
    id: String,
    name: String,
}

/// L'identifiant d'un bureau KWin est un uuid amont (`QUuid::createUuid()`).
/// La validation refuse tout ce qui ne peut pas être embarqué tel quel dans la
/// forme GVariant `<"…">` (quotes, backslash, blancs, contrôles) : fail-closed
/// avant construction de argv, jamais d'échappement au vol.
fn est_identifiant_bureau_valide(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && !id.contains('\n')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Parse la représentation TEXTE qu'imprime `gdbus call` pour la propriété
/// `desktops` — c'est `g_variant_print(valeur, annotate=true)`, un format déterministe :
///
/// ```text
/// (<[(uint32 0, '4f318153-…', 'Bureau 1'), (1, 'ae3484b4-…', "a', b")]>,)
/// ```
///
/// Règles implémentées (toutes mesurées/verbatim passe 34) :
/// - tuple externe + variante `<…>` autour de la liste ;
/// - annotation de type éventuelle avant `[` (`@a(iss)`, listes vides du printer) ;
/// - `uint32 `/`int32 ` annotés UNIQUEMENT sur le premier élément (mais tolérés partout) ;
/// - chaînes à guillemets SIMPLES ou DOUBLES selon le contenu (le printer bascule
///   en doubles dès que le nom contient `'` — cas exigé `', '` de la feuille de
///   route) — avec échappements `\\ \' \" \a \b \f \n \r \t \v \xNN \nnn \uXXXX \Unnnnnnnn` ;
/// - listes vides `[]`, espacements et retours ligne quelconques ;
/// - TOUTE structure inattendue est refusée (`None`) : fail-closed, y compris les
///   formats de l'ancien code (`as` de chaînes, `ao` d'objectpaths) qui ne peuvent
///   plus être confondus avec un a(uss)/(iss) valide.
fn parse_desktops_list(output: &str) -> Option<Vec<DesktopEntry>> {
    let mut r = Repr::new(output);
    r.skip_ws();
    r.expect('(')?;
    r.skip_ws();
    r.expect('<')?;
    r.skip_ws();
    r.skip_annotation()?;
    r.skip_ws();
    r.expect('[')?;
    let mut entries = Vec::new();
    r.skip_ws();
    if r.peek() == Some(']') {
        r.bump();
    } else {
        loop {
            entries.push(parse_entry(&mut r)?);
            r.skip_ws();
            match r.peek() {
                Some(',') => {
                    r.bump();
                }
                Some(']') => {
                    r.bump();
                    break;
                }
                _ => return None,
            }
        }
    }
    r.skip_ws();
    r.expect('>')?;
    r.skip_ws();
    r.expect(',')?;
    r.skip_ws();
    r.expect(')')?;
    r.skip_ws();
    if !r.eof() {
        return None;
    }
    Some(entries)
}

/// Un enregistrement : `(annotation? position, uuid, nom)`.
fn parse_entry(r: &mut Repr) -> Option<DesktopEntry> {
    r.skip_ws();
    r.expect('(')?;
    r.skip_ws();
    r.skip_annotation()?;
    let position = r.number()?;
    r.skip_ws();
    r.expect(',')?;
    r.skip_ws();
    let id = r.string()?;
    r.skip_ws();
    r.expect(',')?;
    r.skip_ws();
    let name = r.string()?;
    r.skip_ws();
    r.expect(')')?;
    Some(DesktopEntry { position, id, name })
}

/// Parse la représentation de la propriété `current` : `(<'uuid'>,)`.
/// `None` pour toute entrée non conforme (fail-closed) — y compris la forme
/// objectpath de l'ancien code, qui ne peut plus être confondue.
fn parse_current(output: &str) -> Option<String> {
    let mut r = Repr::new(output);
    r.skip_ws();
    r.expect('(')?;
    r.skip_ws();
    r.expect('<')?;
    r.skip_ws();
    let id = r.string()?;
    r.skip_ws();
    r.expect('>')?;
    r.skip_ws();
    r.expect(',')?;
    r.skip_ws();
    r.expect(')')?;
    r.skip_ws();
    if !r.eof() {
        return None;
    }
    Some(id)
}

/// Scanner strict de la représentation texte GVariant (sortie humaine de `gdbus call`).
struct Repr {
    chars: Vec<char>,
    p: usize,
}

impl Repr {
    fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            p: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.p).copied()
    }

    fn bump(&mut self) {
        if self.p < self.chars.len() {
            self.p += 1;
        }
    }

    fn eof(&self) -> bool {
        self.p >= self.chars.len()
    }

    fn skip_ws(&mut self) {
        while matches!(
            self.peek(),
            Some(' ') | Some('\t') | Some('\n') | Some('\r')
        ) {
            self.bump();
        }
    }

    fn expect(&mut self, c: char) -> Option<()> {
        if self.peek() == Some(c) {
            self.bump();
            Some(())
        } else {
            None
        }
    }

    /// Consomme une annotation de type (`@a(iss)`, `uint32`, `string`,
    /// `objectpath`, …) suivie d'un blanc. No-op si aucun motif connu — ne peut
    /// jamais manger une donnée (un uuid/début de chaîne ne coïncide pas).
    fn skip_annotation(&mut self) -> Option<()> {
        match self.peek() {
            Some('@') => {
                self.bump();
                while let Some(c) = self.peek() {
                    if c.is_whitespace() {
                        break;
                    }
                    self.bump();
                }
                self.skip_ws();
                Some(())
            }
            _ => {
                for mot in [
                    "uint32",
                    "uint64",
                    "uint16",
                    "int32",
                    "int64",
                    "int16",
                    "byte",
                    "boolean",
                    "bool",
                    "double",
                    "string",
                    "objectpath",
                    "signature",
                    "bytestring",
                    "variant",
                    "handle",
                ] {
                    if self.word_suivi_du_blanc(mot) {
                        return Some(());
                    }
                }
                Some(())
            }
        }
    }

    /// Vrai (et consomme) si `mot` apparaît ici suivi d'au moins un blanc.
    fn word_suivi_du_blanc(&mut self, mot: &str) -> bool {
        let fin = self.p + mot.chars().count();
        if fin >= self.chars.len() {
            return false;
        }
        if self.chars[self.p..fin].iter().collect::<String>() != mot {
            return false;
        }
        if !self.chars[fin].is_whitespace() {
            return false;
        }
        self.p = fin + 1;
        true
    }

    /// Un entier décimal (optionnellement négatif — l'amont marshallant parfois
    /// `position` en signé). Overflow ou caractère non numérique : refus.
    fn number(&mut self) -> Option<i64> {
        let negatif = self.peek() == Some('-');
        if negatif {
            self.bump();
        }
        let debut = self.p;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.bump();
        }
        if self.p == debut {
            return None;
        }
        let texte: String = self.chars[debut..self.p].iter().collect();
        let valeur: i64 = texte.parse().ok()?;
        Some(if negatif { -valeur } else { valeur })
    }

    /// Une chaîne GVariant (guillemets simples ou doubles) avec ses échappements
    /// documentés. AUCUNE annotation de type n'est tolérée avant la chaîne :
    /// les champs `s` de l'API confirmée sont imprimés nus (`'…'`/`"…"`) — un
    /// `objectpath '…'` (ancien format) est refusé. Échappement inconnu ou
    /// terminaison manquante : refus.
    fn string(&mut self) -> Option<String> {
        self.skip_ws();
        let quote = self.peek()?;
        if quote != '\'' && quote != '"' {
            return None;
        }
        self.bump();
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.bump();
            if c == quote {
                return Some(out);
            }
            if c == '\\' {
                let echap = self.peek()?;
                self.bump();
                match echap {
                    '\\' | '\'' | '"' => out.push(echap),
                    'a' => out.push('\u{07}'),
                    'b' => out.push('\u{08}'),
                    'f' => out.push('\u{0C}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'v' => out.push('\u{0B}'),
                    'x' => out.push(self.hex_chiffres(2)? as u8 as char),
                    'u' => out.push(char::from_u32(self.hex_chiffres(4)?)?),
                    'U' => out.push(char::from_u32(self.hex_chiffres(8)?)?),
                    '0'..='7' => out.push(self.octal(echap)? as u8 as char),
                    _ => return None,
                }
            } else {
                out.push(c);
            }
        }
    }

    /// `n` chiffres hexadécimaux consécutifs, valeur retournée.
    fn hex_chiffres(&mut self, n: usize) -> Option<u32> {
        let mut valeur = 0u32;
        for _ in 0..n {
            let c = self.peek()?;
            let chiffre = c.to_digit(16)?;
            self.bump();
            valeur = valeur * 16 + chiffre;
        }
        Some(valeur)
    }

    /// 1 à 3 chiffres octaux consécutifs (le premier déjà consommé), ≤ 0o377.
    fn octal(&mut self, premier: char) -> Option<u32> {
        let mut valeur = premier.to_digit(8)?;
        for _ in 0..2 {
            match self.peek() {
                Some(c) if ('0'..='7').contains(&c) => {
                    let suivante = valeur * 8 + c.to_digit(8)?;
                    if suivante > 0o377 {
                        break;
                    }
                    self.bump();
                    valeur = suivante;
                }
                _ => break,
            }
        }
        Some(valeur)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;
    use std::sync::Mutex;

    // ------------------------------------------------------------------
    // Fixtures VERBATIM — captures réelles du 2026-11-14 (passe 34).
    // ------------------------------------------------------------------

    /// `Properties.Get desktops` sur le bus RÉEL de l'utilisateur
    /// (KWin 6.7.5, Fedora 44 — deux bureaux Plasma par défaut).
    const FIXTURE_REELLE_DESKTOPS: &str = "(<[(uint32 0, '4f318153-66bf-4777-9845-82d1a058aeda', 'Bureau 1'), (1, 'ae3484b4-64e8-49ec-98f9-4a1dda3d3989', 'Bureau 2')]>,)";

    /// `Properties.Get current` sur le bus réel (uuid du bureau actif).
    const FIXTURE_REELLE_CURRENT: &str = "(<'4f318153-66bf-4777-9845-82d1a058aeda'>,)";

    /// `Properties.Get desktops` sur le faux daemon du bus privé (sonde passe 34) :
    /// cinq bureaux adverses — noms contenant la séquence `', '` exigée par la
    /// feuille de route, unicode, nom vide, imprimés par le MÊME `g_variant_print`
    /// que le vrai daemon (guillemets doubles pour tout nom contenant `'`).
    const FIXTURE_ADVERSARIALE_DESKTOPS: &str = "(<[(uint32 0, '4f318153-66bf-4777-9845-82d1a058aeda', 'Bureau 1'), (1, 'ae3484b4-64e8-49ec-98f9-4a1dda3d3989', \"a', b\"), (2, 'c1ffee00-dead-beef-4711-0123456789ab', \"x', 'y\"), (3, 'eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee', 'Bureau é ☃'), (4, '00000000-0000-0000-0000-000000000000', '')]>,)";

    /// `current` adversaire : le bureau actif est celui nommé `a', b`.
    const FIXTURE_ADVERSARIALE_CURRENT: &str = "(<'ae3484b4-64e8-49ec-98f9-4a1dda3d3989'>,)";

    /// Noms contenant `"` (imprimés entre guillemets simples) et `\` (échappé),
    /// vérifiés par le programme GLib `g_variant_print` de la sonde passe 34.
    const FIXTURE_QUOTE_BACKSLASH_DESKTOPS: &str =
        "(<[(uint32 0, '11111111-2222-3333-4444-555555555555', 'd\"q'), (1, '66666666-7777-8888-9999-aaaaaaaaaaaa', \"b'\\\\c\")]>,)";

    // ------------------------------------------------------------------
    // Mock du lanceur : répond selon la PROPRIÉTÉ demandée — l'ordre des
    // appels ne dépend plus d'un curseur positionnel de script.
    // ------------------------------------------------------------------

    #[derive(Debug, Default)]
    struct MockDbusRunner {
        /// `None` = l'appel échoue (exit non nul) ; clé absente = propriété
        /// inexistante côté daemon (exit non nul également).
        properties: Mutex<HashMap<String, Option<String>>>,
    }

    impl MockDbusRunner {
        fn avec(properties: &[(&str, Option<&str>)]) -> Self {
            Self {
                properties: Mutex::new(
                    properties
                        .iter()
                        .map(|(prop, reponse)| ((*prop).to_owned(), (*reponse).map(str::to_owned)))
                        .collect(),
                ),
            }
        }
    }

    impl DbusRunner for MockDbusRunner {
        fn run(&self, args: &[&str]) -> Result<Output> {
            let propriete = args.last().copied().unwrap_or_default();
            let echec = self
                .properties
                .lock()
                .unwrap()
                .get(propriete)
                .map(|reponse| reponse.is_none())
                .unwrap_or(true);
            if echec {
                Ok(output(
                    1,
                    "",
                    "Erreur : GDBus.Error:org.freedesktop.DBus.Error.UnknownProperty",
                ))
            } else {
                let texte = self.properties.lock().unwrap()[propriete]
                    .clone()
                    .unwrap_or_default();
                Ok(output(0, &texte, ""))
            }
        }
    }

    fn output(status: i32, stdout: &str, stderr: &str) -> Output {
        Output {
            status: ExitStatus::from_raw(status),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    // ------------------------------------------------------------------
    // Capacités et sonde.
    // ------------------------------------------------------------------

    #[test]
    fn capacites_kde_avec_native_settings_disponible() {
        let adapter = KwinAdapter::with_runner(Arc::new(MockDbusRunner::default()));
        assert_eq!(adapter.kind(), CompositorKind::KdePlasma);
        assert_eq!(
            adapter.capabilities().state(Capability::NativeSettings),
            CapabilityState::Available
        );
    }

    #[test]
    fn workspaces_reste_inconnu_sans_kwin() {
        let adapter = KwinAdapter::with_runner(Arc::new(MockDbusRunner::default()));
        assert_eq!(
            adapter.capabilities().state(Capability::Workspaces),
            CapabilityState::Unknown
        );
    }

    #[test]
    fn workspaces_disponible_quand_sonde_reussit() {
        let runner = Arc::new(MockDbusRunner::avec(&[
            ("desktops", Some(FIXTURE_REELLE_DESKTOPS)),
            ("current", Some(FIXTURE_REELLE_CURRENT)),
        ]));
        let adapter = KwinAdapter::with_runner(runner);
        assert_eq!(
            adapter.capabilities().state(Capability::Workspaces),
            CapabilityState::Available
        );
    }

    #[test]
    fn workspaces_renvoi_invalide_produit_erreur() {
        let runner = Arc::new(MockDbusRunner::avec(&[(
            "desktops",
            Some("reponse invalide"),
        )]));
        let adapter = KwinAdapter::with_runner(runner);
        assert!(adapter.workspaces().is_err());
    }

    #[test]
    fn workspaces_renvoi_les_bureaux_sondes() {
        let runner = Arc::new(MockDbusRunner::avec(&[
            ("desktops", Some(FIXTURE_REELLE_DESKTOPS)),
            ("current", Some(FIXTURE_REELLE_CURRENT)),
        ]));
        let adapter = KwinAdapter::with_runner(runner);
        let workspaces = adapter.workspaces().unwrap();
        assert_eq!(workspaces.len(), 2);
        assert_eq!(workspaces[0].id, "4f318153-66bf-4777-9845-82d1a058aeda");
        assert_eq!(workspaces[0].name, "Bureau 1");
        assert!(workspaces[0].active);
        assert_eq!(workspaces[1].id, "ae3484b4-64e8-49ec-98f9-4a1dda3d3989");
        assert_eq!(workspaces[1].name, "Bureau 2");
        assert!(!workspaces[1].active);
    }

    /// La séquence `', '` exigée par la feuille de route + unicode + nom vide :
    /// les noms viennent du MÊME tuple que les identifiants (aucun index croisé).
    #[test]
    fn sonde_adversariale_renvoi_cinq_bureaux_noms_exacts() {
        let runner = Arc::new(MockDbusRunner::avec(&[
            ("desktops", Some(FIXTURE_ADVERSARIALE_DESKTOPS)),
            ("current", Some(FIXTURE_ADVERSARIALE_CURRENT)),
        ]));
        let adapter = KwinAdapter::with_runner(runner);
        assert_eq!(
            adapter.capabilities().state(Capability::Workspaces),
            CapabilityState::Available
        );
        let workspaces = adapter.workspaces().unwrap();
        assert_eq!(workspaces.len(), 5);
        assert_eq!(workspaces[0].name, "Bureau 1");
        assert!(!workspaces[0].active);
        assert_eq!(workspaces[1].id, "ae3484b4-64e8-49ec-98f9-4a1dda3d3989");
        assert_eq!(workspaces[1].name, "a', b");
        assert!(workspaces[1].active);
        assert_eq!(workspaces[2].id, "c1ffee00-dead-beef-4711-0123456789ab");
        assert_eq!(workspaces[2].name, "x', 'y");
        assert_eq!(workspaces[3].name, "Bureau é ☃");
        assert_eq!(workspaces[4].id, "00000000-0000-0000-0000-000000000000");
        assert_eq!(workspaces[4].name, "");
    }

    #[test]
    fn snapshot_minimal_si_sonde_echoue() {
        let adapter = KwinAdapter::with_runner(Arc::new(MockDbusRunner::default()));
        let snapshot = adapter.snapshot().unwrap();
        assert_eq!(snapshot.compositor, CompositorKind::KdePlasma);
        assert_eq!(snapshot.version, None);
        assert!(snapshot.workspaces.is_empty());
        assert!(snapshot.native_surfaces.is_empty());
    }

    #[test]
    fn snapshot_inclut_les_workspaces_quand_sonde_reussit() {
        let runner = Arc::new(MockDbusRunner::avec(&[
            ("desktops", Some(FIXTURE_ADVERSARIALE_DESKTOPS)),
            ("current", Some(FIXTURE_ADVERSARIALE_CURRENT)),
        ]));
        let adapter = KwinAdapter::with_runner(runner);
        let snapshot = adapter.snapshot().unwrap();
        assert_eq!(snapshot.workspaces.len(), 5);
        assert!(snapshot.native_surfaces.is_empty());
    }

    /// Un appel `current` qui échoue est toléré : la sonde reste valable,
    /// aucun bureau n'est marqué actif (comportement de l'ancien code conservé).
    #[test]
    fn current_absent_aucun_bureau_actif() {
        let runner = Arc::new(MockDbusRunner::avec(&[
            ("desktops", Some(FIXTURE_REELLE_DESKTOPS)),
            ("current", None),
        ]));
        let adapter = KwinAdapter::with_runner(runner);
        let workspaces = adapter.workspaces().unwrap();
        assert_eq!(workspaces.len(), 2);
        assert!(workspaces.iter().all(|ws| !ws.active));
    }

    /// Une réponse `current` PRÉSENTE mais malformée est refusée (fail-closed) —
    /// l'ancien code l'aurait avalée comme une chaîne quelconque.
    #[test]
    fn current_garbage_fait_echouer_la_sonde() {
        let runner = Arc::new(MockDbusRunner::avec(&[
            ("desktops", Some(FIXTURE_REELLE_DESKTOPS)),
            ("current", Some("garbage complet")),
        ]));
        let adapter = KwinAdapter::with_runner(runner);
        assert!(adapter.workspaces().is_err());
        assert_eq!(
            adapter.capabilities().state(Capability::Workspaces),
            CapabilityState::Unknown
        );
    }

    #[test]
    fn focus_workspace_requiert_workspaces() {
        let mut adapter = KwinAdapter::with_runner(Arc::new(MockDbusRunner::default()));
        assert!(matches!(
            adapter.focus_workspace("4f318153-66bf-4777-9845-82d1a058aeda"),
            Err(IslansiaError::Unsupported { .. })
        ));
    }

    #[test]
    fn focus_workspace_valide_envoie_properties_set_current() {
        #[derive(Debug)]
        struct RecordingRunner(Mutex<Vec<Vec<String>>>);
        impl DbusRunner for RecordingRunner {
            fn run(&self, args: &[&str]) -> Result<Output> {
                self.0
                    .lock()
                    .unwrap()
                    .push(args.iter().map(|s| (*s).to_owned()).collect());
                Ok(output(0, "", ""))
            }
        }
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let mut adapter = KwinAdapter::with_runner(runner.clone());
        adapter
            .capabilities
            .set(Capability::Workspaces, CapabilityState::Available);
        adapter
            .focus_workspace("ae3484b4-64e8-49ec-98f9-4a1dda3d3989")
            .unwrap();
        let calls = runner.0.lock().unwrap();
        let last = calls.last().expect("aucun appel enregistre");
        // L'API réelle 6.x : écriture de la propriété `current`, PAS de méthode
        // SetCurrentDesktop (inexistante — introspection verbatim passe 34).
        assert!(
            last.iter()
                .any(|arg| arg == "org.freedesktop.DBus.Properties.Set"),
            "méthode Properties.Set absente : {last:?}"
        );
        assert!(last.contains(&"current".to_owned()), "{last:?}");
        assert!(
            last.contains(&"<\"ae3484b4-64e8-49ec-98f9-4a1dda3d3989\">".to_owned()),
            "forme variante GVariant absente : {last:?}"
        );
        assert!(
            !last.iter().any(|arg| arg.ends_with("SetCurrentDesktop")),
            "l'ancienne méthode inexistante ne doit plus être appelée : {last:?}"
        );
    }

    #[test]
    fn focus_workspace_id_invalide_retourne_erreur() {
        let mut adapter = KwinAdapter::with_runner(Arc::new(MockDbusRunner::avec(&[])));
        adapter
            .capabilities
            .set(Capability::Workspaces, CapabilityState::Available);
        // Vide, saut de ligne, trop long.
        assert!(adapter.focus_workspace("").is_err());
        assert!(adapter.focus_workspace("a\nb").is_err());
        assert!(adapter.focus_workspace(&"a".repeat(257)).is_err());
        // Tout ce qui casserait la forme GVariant `<"…">` : fail-closed.
        assert!(adapter.focus_workspace("a'b").is_err());
        assert!(adapter.focus_workspace("a\"b").is_err());
        assert!(adapter.focus_workspace("a\\b").is_err());
        assert!(adapter.focus_workspace("a b").is_err());
        assert!(adapter.focus_workspace("\t").is_err());
        assert!(adapter
            .focus_workspace("/VirtualDesktopManager/Desktops/0")
            .is_err());
    }

    #[test]
    fn suspend_restore_sont_unsupported() {
        let mut adapter = KwinAdapter::with_runner(Arc::new(MockDbusRunner::default()));
        assert!(matches!(
            adapter.suspend_native_surfaces(),
            Err(IslansiaError::Unsupported { .. })
        ));

        let token = SuspensionToken {
            snapshot: adapter.snapshot().unwrap(),
        };
        assert!(matches!(
            adapter.restore_native_surfaces(&token),
            Err(IslansiaError::Unsupported { .. })
        ));
    }

    // ------------------------------------------------------------------
    // Parsing : struct valide vs garbage (fail-closed).
    // ------------------------------------------------------------------

    #[test]
    fn parse_fixture_reelle_deux_bureaux() {
        let entries = parse_desktops_list(FIXTURE_REELLE_DESKTOPS).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].position, 0);
        assert_eq!(entries[0].id, "4f318153-66bf-4777-9845-82d1a058aeda");
        assert_eq!(entries[0].name, "Bureau 1");
        assert_eq!(entries[1].position, 1);
        assert_eq!(entries[1].id, "ae3484b4-64e8-49ec-98f9-4a1dda3d3989");
        assert_eq!(entries[1].name, "Bureau 2");
    }

    #[test]
    fn parse_fixture_adversariale_cinq_noms() {
        let entries = parse_desktops_list(FIXTURE_ADVERSARIALE_DESKTOPS).unwrap();
        let noms: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(noms, vec!["Bureau 1", "a', b", "x', 'y", "Bureau é ☃", ""]);
    }

    #[test]
    fn parse_noms_avec_double_quote_et_backslash() {
        let entries = parse_desktops_list(FIXTURE_QUOTE_BACKSLASH_DESKTOPS).unwrap();
        assert_eq!(entries[0].name, "d\"q");
        assert_eq!(entries[1].name, "b'\\c");
    }

    /// Listes vides : forme sans annotation `(<[]>,)` et forme annotée du
    /// printer `(<@a(iss) []>,)` (annotation + variante + tuple externe).
    #[test]
    fn parse_liste_vide_formes_reelles() {
        assert_eq!(parse_desktops_list("(<[]>,)"), Some(Vec::new()));
        assert_eq!(parse_desktops_list("(<@a(iss) []>,)"), Some(Vec::new()));
    }

    /// Le printer plie les longues listes sur plusieurs lignes — espacements
    /// quelconques tolérés, annotation `int32` (signé) acceptée comme `uint32`.
    #[test]
    fn parse_multi_ligne_et_annotations() {
        let multi =
            "(\n  <[\n    (int32 0, 'u1', 'Un'),\n    (1, 'u2', \"Deux',\trois\")\n  ]>,\n)";
        let entries = parse_desktops_list(multi).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].position, 0);
        assert_eq!(entries[1].name, "Deux',\trois");
    }

    /// Garbage : toute structure non conforme est refusée — jamais interprétée.
    #[test]
    fn parse_garbage_est_refuse() {
        let garbage = [
            "",
            "reponse invalide",
            "<[]",
            "(<[(0, 'u', 'n')]>,",         // parenthèse finale absente
            "(<[(0, 'u', 'n']>,)",         // tuple d'entrée non fermé
            "(<[(0, 'u')]>,)",             // arity du struct ≠ 3
            "(<[(0, 'u', 'n', 'x')]>,)",   // arity ≠ 3 (excès)
            "(<[(0, 'u', 'n')]>,) X",      // ordure après la réponse
            "(<[(0, 'u', 'n')]>,)X",       // idem sans blanc
            "(<[(-1, 'u', 'n')]>,",        // tronqué
            "(<[('u', 0, 'n')]>,)",        // uuid en 1er (numéro attendu)
            "(<[(0, 'u', 'n']>",           // > manquant
            "(<['n']>,)",                  // pas un struct
            "(<[(0, 'u', n')]>,)",         // chaîne sans quote ouvrante
            "(<[(0, 'u', 'a\\q b')]>,)",   // échappement inconnu
            "(<[(0, 'u', 'a\\u00' )]>,)",  // \u tronqué
            "(<[(0, 'u', \"sans fin)]>,)", // quote fermante manquante
        ];
        for cas in garbage {
            assert!(
                parse_desktops_list(cas).is_none(),
                "le garbage devait être refusé : {cas:?}"
            );
        }
    }

    /// Les formats de l'ANCIEN code (listes `as` de chaînes, `ao` d'objectpaths)
    /// ne peuvent plus être confondus avec un a(uss) valide : refus net.
    #[test]
    fn parse_formats_anciens_rejetes() {
        assert!(parse_desktops_list("(<['Desktop 1', 'Desktop 2']>,)").is_none());
        assert!(parse_desktops_list("(<[objectpath '/VirtualDesktopManager/Desktops/0', '/VirtualDesktopManager/Desktops/1']>,)").is_none());
        assert!(
            parse_desktops_list("(<[objectpath '/VirtualDesktopManager/Desktops/1']>,").is_none()
        );
    }

    #[test]
    fn parse_current_fixture_reelle() {
        assert_eq!(
            parse_current(FIXTURE_REELLE_CURRENT),
            Some("4f318153-66bf-4777-9845-82d1a058aeda".to_owned())
        );
    }

    #[test]
    fn parse_current_garbage_et_objectpath_rejetes() {
        for cas in [
            "",
            "garbage",
            "(<objectpath '/VirtualDesktopManager/Desktops/1'>,)", // ancien code
            "(<'uuid'>",                                           // tronqué
            "(<'uuid'>,) X",                                       // ordure finale
            "(<''> '',)",                                          // double élément
        ] {
            assert_eq!(parse_current(cas), None, "devait être refusé : {cas:?}");
        }
    }

    /// La validation du focus est fail-closed avant construction de argv.
    #[test]
    fn identifiants_de_bureau_valides() {
        assert!(est_identifiant_bureau_valide(
            "4f318153-66bf-4777-9845-82d1a058aeda"
        ));
        assert!(est_identifiant_bureau_valide("1"));
        assert!(!est_identifiant_bureau_valide(""));
        assert!(!est_identifiant_bureau_valide("a'b"));
        assert!(!est_identifiant_bureau_valide("a\"b"));
        assert!(!est_identifiant_bureau_valide("a\\b"));
        assert!(!est_identifiant_bureau_valide("a b"));
        assert!(!est_identifiant_bureau_valide("a\nb"));
        assert!(!est_identifiant_bureau_valide(&"a".repeat(257)));
    }
}
