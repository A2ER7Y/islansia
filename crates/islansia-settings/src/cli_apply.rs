//! Voie CLI de l'app Paramètres — `--apply` et `--print-path` (contrat posé
//! par le Master, stub remplacé ; `main.rs` appelle [`run`] AVANT toute
//! initialisation du GUI et `mod cli_apply;` y est déjà déclaré).
//!
//! - [`run`] rend `None` si les arguments ne sont PAS une commande de la voie
//!   CLI : le GUI démarre alors normalement et l'historique reste intact
//!   (`--help`, `--config`, `--page` et l'erreur « argument inconnu »
//!   restent l'affaire de `Flags::parse` (main.rs:105-136) — usage et aide
//!   inchangés) ;
//! - `--apply clé=valeur…` : décodage des pivots `glass-mix`, `audio-volume`,
//!   `brightness-level`, chargement de la configuration au chemin résolu
//!   exactement comme le GUI (`--config` explicite, sinon
//!   `crate::default_config_path` — le calcul de main.rs:1074-1080 est
//!   réutilisé TEL QUEL, aucune copie locale), application par
//!   [`apply::apply_keys`], puis [`apply::projection_puis_ecriture`] :
//!   validate → save_atomic → projection, la MÊME CHAÎNE que `Message::Save`
//!   (main.rs:390-417). Un champ non fourni n'est jamais modifié — la
//!   fusion avec la configuration existante est portée par le chargement
//!   (s'il n'existe pas encore, la configuration par défaut fait foi, comme
//!   la GUI démarre alors sur `IslansiaConfig::default()`).
//! - `--print-path [config|projection]` : imprime un chemin par ligne puis
//!   quitte — le banc vérifie la résolution sans rien démarrer. Sans cible,
//!   les DEUX chemins sortent (config, puis projection) ; le chemin de
//!   projection honore `ISLANSIA_SCENE_STEM` (défaut « island »).
//!
//! Codes de sortie : 0 ok ; 2 mauvaise clé ou mauvaise forme (clé inconnue,
//! valeur hors forme, usage fautif) ; 3 configuration refusée (chargement
//! impossible d'un fichier existant ou `validate()` en refus typé) ;
//! 4 échec disque (enregistrement ou projection). Les messages d'erreur sont
//! clairs et vont sur stderr : jamais de trace (backtrace), jamais de panic
//! sur un argument — et aucun argument arbitraire n'est recopié (§20.1,
//! discipline `Flags::parse`), seuls les noms de champs et les formes
//! attendues dépassent.
//!
//! Formes de valeur acceptées (contrat « 0..100 pour cents entiers ou
//! décimaux 0..1 après un signe % ») :
//! - entier sans unité 0..=100 → pour cent (60 → 0.6, comme le curseur) ;
//! - décimal 0..=1 avec un point → fraction telle quelle (0.6 → 0.6) ;
//! - nombre 0..=100 suivi d'un signe % → pour cent (60% → 0.6 ; 0.6% →
//!   0.006, sémantique % identique à pleamar : `Num(number / 100.0)`) ;
//! - signe % suivi d'un décimal 0..=1 → fraction marquée (%0.6 → 0.6).
//! Toute autre forme (négatif, exposant, hexadécimal, NaN, « 60.5 » sans
//! unité…) est un refus — un pour cent décimal s'écrit `60.5%`, une
//! fraction boréale directe s'écrit `0.605`.

#[path = "apply.rs"]
pub mod apply;

use apply::{apply_keys, projection_puis_ecriture, Cle, ErreurApplication};
use islansia_core::config::IslansiaConfig;
use islansia_core::projection;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::PathBuf;

const USAGE_VOIE_CLI: &str = "\
usage : islansia-settings --apply CLÉ=VALEUR… [--config FICHIER]
        islansia-settings --print-path [config|projection] [--config FICHIER]

clés : glass-mix, audio-volume, brightness-level
valeurs : entier 0..=100 (pour cent) ou décimal 0..=1 avec un point
(fraction) ; le signe % marque l'unité pour cent (60% = 0.6) ou la forme
fractionnaire décimale (%0.6 = 0.6).
codes de sortie : 0 ok · 2 argument ou valeur refusée · 3 configuration
refusée · 4 échec disque";

const RC_OK: i32 = 0;
const RC_FORME: i32 = 2;
const RC_VALIDATION: i32 = 3;
const RC_DISQUE: i32 = 4;

/// Le point d'entrée de la voie CLI. Rend `None` quand les arguments ne
/// décrivent pas une commande CLI (le GUI prend la main) ; sinon exécute la
/// commande et rend le code de sortie de process.
pub fn run(arguments: impl Iterator<Item = OsString>) -> Option<i32> {
    let mut sortie = std::io::stdout();
    let mut erreurs = std::io::stderr();
    run_vers(arguments, &mut sortie, &mut erreurs)
}

/// Variante de [`run`] envoyant tout vers les rédacteurs fournis (tests) :
/// même comportement, sortie et erreurs capturables sans encapsuler stdout.
pub fn run_vers(
    arguments: impl Iterator<Item = OsString>,
    sortie: &mut dyn Write,
    erreurs: &mut dyn Write,
) -> Option<i32> {
    match parse_commande(arguments)? {
        Err(message) => {
            let _ = writeln!(erreurs, "islansia-settings : {message}\n{USAGE_VOIE_CLI}");
            Some(RC_FORME)
        }
        Ok(commande) => Some(executer(commande, sortie, erreurs)),
    }
}

/// Destination d'un chemin demandé à `--print-path`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cible {
    /// Le config.json résolu de l'app Paramètres.
    Config,
    /// Le config.json projeté dans le dossier `files` de la scène.
    Projection,
}

/// Une commande de la voie CLI.
enum Commande {
    /// Appliquer des pivots puis enregistrer et projeter.
    Appliquer {
        cles: Vec<(Cle, f64)>,
        chemin_config: Option<PathBuf>,
    },
    /// Imprimer les chemins résolus, un par ligne.
    ImprimerChemins {
        cibles: Vec<Cible>,
        chemin_config: Option<PathBuf>,
    },
}

/// Résultat du décodage d'une affectation CLÉ=VALEUR de `--apply`.
enum Affectation {
    /// Clé connue, valeur décodée en fraction 0..1.
    Ok((Cle, f64)),
    /// Clé hors liste fermée (le message liste les clés connues).
    CleInconnue,
    /// Token sans signe `=`.
    SansEgal,
    /// Clé connue mais valeur hors forme attendue (champ nommé).
    ValeurRefusee(&'static str),
}

/// Reconnaît une commande de la voie CLI parmi les arguments. La détection
/// d'abord : UN SEUL token `--apply` ou `--print-path` déclenche la voie CLI,
/// sinon `None` — le GUI garde la main sur TOUS les autres arguments
/// (`--help` seul, inconnus, `--config` seul, positionnels). Une fois la voie
/// CLI engagée, les règles de `--config` sont reproduites exactement de
/// `Flags::parse` (main.rs:109-116) : un fichier est exigé, ne peut pas
/// commencer par `--` et n'est donné qu'une fois. Aucun argument arbitraire
/// n'est jamais recopié dans un message.
fn parse_commande(
    arguments: impl Iterator<Item = OsString>,
) -> Option<std::result::Result<Commande, String>> {
    let arguments: Vec<OsString> = arguments.into_iter().collect();
    let est_voie_cli = arguments.iter().any(|argument| {
        argument == OsStr::new("--apply") || argument == OsStr::new("--print-path")
    });
    if !est_voie_cli {
        return None;
    }
    let mut arguments = arguments.into_iter();
    let mut commande: Option<Commande> = None;
    let mut chemin_config: Option<PathBuf> = None;
    while let Some(argument) = arguments.next() {
        let texte = argument.to_string_lossy();
        match texte.as_ref() {
            "--apply" | "--print-path" => {
                if commande.is_some() {
                    return Some(Err(
                        "une seule commande par invocation (--apply ou --print-path)".to_owned(),
                    ));
                }
                commande = Some(match texte.as_ref() {
                    "--apply" => Commande::Appliquer {
                        cles: Vec::new(),
                        chemin_config: None,
                    },
                    _ => Commande::ImprimerChemins {
                        cibles: Vec::new(),
                        chemin_config: None,
                    },
                });
            }
            "--config" => {
                let valeur = match arguments
                    .next()
                    .filter(|valeur| !valeur.to_string_lossy().starts_with("--"))
                {
                    Some(valeur) => valeur,
                    None => return Some(Err("--config exige un fichier".to_owned())),
                };
                if chemin_config.replace(PathBuf::from(valeur)).is_some() {
                    return Some(Err("--config est donné deux fois".to_owned()));
                }
            }
            "-h" | "--help" => {
                return Some(Err(
                    "l'aide seule s'obtient par `islansia-settings --help` ; \
                     en voie CLI, l'usage est celui ci-dessous"
                        .to_owned(),
                ));
            }
            _ if texte.starts_with('-') => {
                return Some(Err("argument inconnu pour la voie CLI".to_owned()));
            }
            _ => match commande.as_mut() {
                Some(Commande::Appliquer { cles, .. }) => match parser_affectation(&texte) {
                    Affectation::Ok(pa) => {
                        if cles.iter().any(|(cle, _)| *cle == pa.0) {
                            return Some(Err("clé donnée deux fois".to_owned()));
                        }
                        cles.push(pa);
                    }
                    Affectation::CleInconnue => {
                        return Some(Err("clé inconnue : les clés connues sont glass-mix, \
                             audio-volume, brightness-level"
                            .to_owned()));
                    }
                    Affectation::SansEgal => {
                        return Some(Err("affectation attendue CLÉ=VALEUR".to_owned()));
                    }
                    Affectation::ValeurRefusee(cle) => {
                        return Some(Err(format!(
                            "valeur refusée pour {cle} : forme attendue 0..=100 \
                             (pour cent) ou 0..=1 avec un point (fraction), le signe \
                             % étant l'unité après ou le marqueur avant"
                        )));
                    }
                },
                Some(Commande::ImprimerChemins { cibles, .. }) => {
                    let cible = match texte.as_ref() {
                        "config" => Cible::Config,
                        "projection" => Cible::Projection,
                        _ => {
                            return Some(Err(
                                "cible inconnue : config ou projection attendues".to_owned()
                            ));
                        }
                    };
                    if !cibles.contains(&cible) {
                        cibles.push(cible);
                    }
                }
                None => {
                    return Some(Err(
                        "valeur fournie sans commande (--apply ou --print-path)".to_owned(),
                    ));
                }
            },
        }
    }
    let commande = commande.expect("voie CLI : une commande a été détectée");
    if let Commande::Appliquer { cles, .. } = &commande {
        if cles.is_empty() {
            return Some(Err(
                "--apply exige au moins une affectation CLÉ=VALEUR".to_owned()
            ));
        }
    }
    let commande = match commande {
        Commande::Appliquer { cles, .. } => Commande::Appliquer {
            cles,
            chemin_config,
        },
        Commande::ImprimerChemins { cibles, .. } => Commande::ImprimerChemins {
            cibles,
            chemin_config,
        },
    };
    Some(Ok(commande))
}

/// Décode une affectation `clé=valeur` : la clé fait partie de la liste
/// fermée des pivots, la valeur suit les quatre formes du contrat (voir le
/// module). La valeur n'est jamais recopiée dans un message de refus.
fn parser_affectation(texte: &str) -> Affectation {
    let (cle, valeur) = match texte.split_once('=') {
        Some(paire) => paire,
        None => return Affectation::SansEgal,
    };
    match parse_valeur(valeur) {
        Some(fraction) => match cle {
            "glass-mix" => Affectation::Ok((Cle::GlassMix, fraction)),
            "audio-volume" => Affectation::Ok((Cle::AudioVolume, fraction)),
            "brightness-level" => Affectation::Ok((Cle::BrightnessLevel, fraction)),
            _ => Affectation::CleInconnue,
        },
        None => match cle {
            "glass-mix" => Affectation::ValeurRefusee(Cle::GlassMix.as_str()),
            "audio-volume" => Affectation::ValeurRefusee(Cle::AudioVolume.as_str()),
            "brightness-level" => Affectation::ValeurRefusee(Cle::BrightnessLevel.as_str()),
            _ => Affectation::CleInconnue,
        },
    }
}

/// Décode une valeur suivant le contrat (fraction 0..1 en sortie) :
/// `60` → 0.6, `60%` → 0.6, `0.6` → 0.6, `%0.6` → 0.6, `0.6%` → 0.006.
/// `None` = forme ou borne refusée.
fn parse_valeur(brut: &str) -> Option<f64> {
    if brut.contains('%') {
        // Le signe % n'appartient qu'à UNE extrémité : deux signes ou un
        // signe isolé sont des refus, jamais une extraction partielle.
        if let Some(nombre) = brut.strip_suffix('%') {
            if nombre.contains('%') {
                return None;
            }
            let valeur = parse_nombre_strict(nombre)?;
            return ((0.0..=100.0).contains(&valeur)).then_some(valeur / 100.0);
        }
        if let Some(reste) = brut.strip_prefix('%').filter(|_| brut.len() > 1) {
            if reste.contains('%') {
                return None;
            }
            let valeur = parse_nombre_strict(reste)?;
            return ((0.0..=1.0).contains(&valeur)).then_some(valeur);
        }
        None
    } else {
        let valeur = parse_nombre_strict(brut)?;
        if brut.contains('.') {
            ((0.0..=1.0).contains(&valeur)).then_some(valeur)
        } else {
            ((0.0..=100.0).contains(&valeur)).then_some(valeur / 100.0)
        }
    }
}

/// Seul un nombre décimal ASCII plat passe : chiffres avec au plus UN point,
/// signe interdit, pas d'exposant ni d'hexadécimal — les formes pièges
/// `1e2`, `0x1f`, `nan`, `inf`, `-0.5`, `+5`, blancs sont des refus (jamais
/// un clamp ni une assimilation à zéro). La borne reste à l'appelant (le
/// domaine 0..=100 ou 0..=1 dépend de la forme).
fn parse_nombre_strict(texte: &str) -> Option<f64> {
    if texte.is_empty() {
        return None;
    }
    let mut points = 0;
    for caractere in texte.chars() {
        match caractere {
            '0'..='9' => {}
            '.' => {
                points += 1;
                if points > 1 {
                    return None;
                }
            }
            _ => return None,
        }
    }
    texte.parse::<f64>().ok()
}

/// Exécute la commande reconnue. Rc documenté au module ; les messages
/// d'erreur prennent la forme « islansia-settings : … » sur stderr.
fn executer(commande: Commande, sortie: &mut dyn Write, erreurs: &mut dyn Write) -> i32 {
    match commande {
        Commande::ImprimerChemins {
            cibles,
            chemin_config,
        } => {
            // Sans cible explicite : les DEUX chemins (config puis
            // projection), un par ligne — le banc vérifie les deux.
            let cibles: Vec<Cible> = if cibles.is_empty() {
                vec![Cible::Config, Cible::Projection]
            } else {
                cibles
            };
            let chemin_config = chemin_config.unwrap_or_else(crate::default_config_path);
            for cible in cibles {
                match cible {
                    Cible::Config => {
                        let _ = writeln!(sortie, "{}", chemin_config.display());
                    }
                    Cible::Projection => match projection::user_island_projection_path() {
                        Ok(chemin) => {
                            let _ = writeln!(sortie, "{}", chemin.display());
                        }
                        Err(erreur) => {
                            // Stem refusé (ISLANSIA_SCENE_STEM invalide) :
                            // forme d'environnement mauvaise → rc 2.
                            let _ = writeln!(
                                erreurs,
                                "islansia-settings : chemin de projection \
                                 indisponible : {erreur}"
                            );
                            return RC_FORME;
                        }
                    },
                }
            }
            RC_OK
        }
        Commande::Appliquer {
            cles,
            chemin_config,
        } => executer_appliquer(cles, chemin_config, sortie, erreurs),
    }
}

/// Charge, applique, enregistre et projette — la chaîne du GUI
/// (`Message::Save`) hors interface. Une configuration existante qui ne
/// charge PAS bloque l'écriture pour préserver le fichier (même discipline
/// que `SettingsApp::new`, main.rs:329-345) : jamais d'écrasement d'un
/// fichier illisible, et aucune projection n'est tentée.
fn executer_appliquer(
    cles: Vec<(Cle, f64)>,
    chemin_config: Option<PathBuf>,
    sortie: &mut dyn Write,
    erreurs: &mut dyn Write,
) -> i32 {
    let chemin_config = chemin_config.unwrap_or_else(crate::default_config_path);
    let mut configuration = if chemin_config.exists() {
        match IslansiaConfig::load(&chemin_config) {
            Ok(configuration) => configuration,
            Err(erreur) => {
                let _ = writeln!(
                    erreurs,
                    "islansia-settings : configuration existante invalide : \
                     écriture bloquée pour préserver le fichier ({erreur})"
                );
                return RC_VALIDATION;
            }
        }
    } else {
        IslansiaConfig::default()
    };
    let resultat = apply_keys(&mut configuration, &cles)
        .and_then(|()| projection_puis_ecriture(&configuration, &chemin_config));
    match resultat {
        Ok(()) => {
            let _ = writeln!(
                sortie,
                "Réglages appliqués ; configuration enregistrée, île mise \
                 à jour à chaud."
            );
            RC_OK
        }
        Err(erreur) => {
            let code = match &erreur {
                ErreurApplication::Cle(_) => RC_FORME,
                ErreurApplication::Validation(_) => RC_VALIDATION,
                ErreurApplication::Ecriture(_) => RC_DISQUE,
                ErreurApplication::Projection(_) => RC_DISQUE,
            };
            let _ = writeln!(erreurs, "islansia-settings : {erreur}");
            code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::{Mutex, MutexGuard};

    /// Les tests qui réécrivent l'environnement se sérialisent : même
    /// binaire, un seul fil qui mute à la fois.
    static VERROU_ENV: Mutex<()> = Mutex::new(());

    fn verrou_env() -> MutexGuard<'static, ()> {
        VERROU_ENV
            .lock()
            .unwrap_or_else(|empoisonné| empoisonné.into_inner())
    }

    /// Réécrit des variables pour la durée du test et les remet EXACTEMENT
    /// comme trouvées (présente ou absente), y compris sur un panic.
    struct RestaurateurEnv(Vec<(&'static str, Option<OsString>)>);

    impl RestaurateurEnv {
        fn nouveau(modifications: &[(&'static str, Option<&str>)]) -> Self {
            let mut gardés = Vec::new();
            for (nom, valeur) in modifications {
                gardés.push((*nom, std::env::var_os(nom)));
                match valeur {
                    Some(valeur) => std::env::set_var(nom, valeur),
                    None => std::env::remove_var(nom),
                }
            }
            RestaurateurEnv(gardés)
        }
    }

    impl Drop for RestaurateurEnv {
        fn drop(&mut self) {
            for (nom, ancienne) in &self.0 {
                if let Some(valeur) = ancienne {
                    std::env::set_var(nom, valeur);
                } else {
                    std::env::remove_var(nom);
                }
            }
        }
    }

    /// Banc dérivable pour chaque test : XDG_CONFIG_HOME et XDG_DATA_HOME y
    /// pointent, jamais dans le profil réel (patron des tests projection).
    fn banc(nom: &str) -> PathBuf {
        let chemin =
            std::env::temp_dir().join(format!("islansia-voie-cli-{}-{nom}", std::process::id()));
        let _ = std::fs::remove_dir_all(&chemin);
        std::fs::create_dir_all(&chemin).expect("banc créable");
        chemin
    }

    /// Capte sortie et erreurs d'une invocation complète de la voie CLI.
    fn capte(invocation: &[&str]) -> (Option<i32>, String, String) {
        let mut sortie: Vec<u8> = Vec::new();
        let mut erreurs: Vec<u8> = Vec::new();
        let code = run_vers(
            invocation.iter().map(OsString::from),
            &mut sortie,
            &mut erreurs,
        );
        (
            code,
            String::from_utf8_lossy(&sortie).into_owned(),
            String::from_utf8_lossy(&erreurs).into_owned(),
        )
    }

    // — Grammaire des valeurs (pure).
    #[test]
    fn parse_valeur_formes_du_contrat() {
        // Entier pour cent / fraction décimale / unité % / marqueur %.
        assert_eq!(parse_valeur("60"), Some(0.6));
        assert_eq!(parse_valeur("100"), Some(1.0));
        assert_eq!(parse_valeur("0"), Some(0.0));
        assert_eq!(parse_valeur("60%"), Some(0.6));
        assert_eq!(parse_valeur("37.5%"), Some(0.375));
        assert_eq!(parse_valeur("0.006"), Some(0.006));
        assert_eq!(parse_valeur("%0.6"), Some(0.6));
        // La sémantique % est celle de pleamar : % = /100, MÊME sur un
        // décimal — jamais une assimilation surprise à la fraction.
        assert_eq!(parse_valeur("0.6%"), Some(0.006));
        // Bornes incluses des deux côtés.
        assert_eq!(parse_valeur("100%"), Some(1.0));
        assert_eq!(parse_valeur("%1"), Some(1.0));
        assert_eq!(parse_valeur("%0"), Some(0.0));
        assert_eq!(parse_valeur("1"), Some(0.01), "entier nu = pour cent");
        // Refus : hors bornes, hors forme, pièges d'entrée f64.
        assert_eq!(parse_valeur("101"), None);
        assert_eq!(parse_valeur("1.5"), None, "décimal sans % borné 0..1");
        assert_eq!(parse_valeur("60.5"), None, "pour cent décimal exige %");
        assert_eq!(parse_valeur("-1"), None);
        assert_eq!(parse_valeur("1e2"), None);
        assert_eq!(parse_valeur("0x10"), None);
        assert_eq!(parse_valeur("abc"), None);
        assert_eq!(parse_valeur(""), None);
        assert_eq!(parse_valeur("%"), None);
        assert_eq!(parse_valeur("%%"), None);
        assert_eq!(parse_valeur("%0.6%"), None);
        assert_eq!(parse_valeur("1 %"), None);
        assert_eq!(parse_valeur("60 %"), None);
        assert_eq!(parse_valeur("nan"), None);
        assert_eq!(parse_valeur("inf"), None);
        assert_eq!(parse_valeur("+5"), None);
        assert_eq!(parse_valeur("1..2"), None);
    }

    // — Hors voie CLI : le GUI garde la main (aucun changement historique).
    #[test]
    fn hors_commande_cli_rend_none() {
        for invocation in [
            vec![],
            vec!["--help"],
            vec!["-h"],
            vec!["--config", "f.json"],
            vec!["--page", "general"],
            vec!["x=y"],
            vec!["20"],
            vec!["--pgae", "general"],
        ] {
            let mut sortie: Vec<u8> = Vec::new();
            let mut erreurs: Vec<u8> = Vec::new();
            assert!(
                run_vers(
                    invocation.iter().map(OsString::from),
                    &mut sortie,
                    &mut erreurs
                )
                .is_none(),
                "aucune commande CLI ne se cache dans {invocation:?}"
            );
            assert!(sortie.is_empty() && erreurs.is_empty());
        }
    }

    // — Refus d'usage : rc 2, usage étendu imprimé, argument jamais recopié.
    #[test]
    fn usages_fautifs_rendus_rc2() {
        for invocation in [
            vec!["--apply"],
            vec!["--apply", "glass-mix"],                      // sans =
            vec!["--apply", "potate=10"],                      // clé inconnue
            vec!["--apply", "glass-mix=101"],                  // hors borne
            vec!["--apply", "glass-mix=abc"],                  // hors forme
            vec!["--apply", "glass-mix=0.6", "glass-mix=0.7"], // deux fois
            vec!["--apply", "glass-mix", "audio-volume=1"],    // sans =
            vec!["--apply", "sans-valeur", "--config"],        // config sans fichier
            vec!["--apply", "glass-mix=1", "--print-path"],    // deux commandes
            vec!["--apply", "glass-mix=1", "--page", "theme"], // inconnue
            vec!["--apply", "glass-mix=1", "--help"],          // aide dans la voie
            vec!["--print-path", "potate"],                    // cible inconnue
            vec!["--print-path", "config", "potate"],
        ] {
            let (code, sortie, erreurs) = capte(&invocation);
            assert_eq!(code, Some(2), "{invocation:?} : {erreurs}");
            assert!(
                erreurs.contains("usage : islansia-settings --apply"),
                "usage étendu attendu sur stderr pour {invocation:?} : {erreurs}"
            );
            assert!(sortie.is_empty(), "rien sur stdout en échec");
            // Discipline §20.1 : aucune valeur ni cible refusée ne dépasse
            // dans les messages. Les exemples « 0.6 » de l'usage sont
            // statiques et ne comptent pas comme recopie d'argument.
            for interdit in ["101", "abc", "potate", "20", "0.7", "1.5", "sans-valeur"] {
                assert!(
                    !erreurs.contains(interdit),
                    "{interdit} recopié dans : {erreurs}"
                );
            }
        }
        // La liste des clés connues est bien imprimée en cas de clé inconnue.
        let (_, _, erreurs) = capte(&["--apply", "volume=10"]);
        assert!(
            erreurs.contains("glass-mix, audio-volume, brightness-level"),
            "clés connues listées : {erreurs}"
        );
    }

    /// Chemin projeté attendu dans un banc, pour un stem donné — la même
    /// composition que `scene_projection_path_for` (islansia-core).
    fn chemin_projete(banc: &Path, stem: &str) -> PathBuf {
        banc.join("data")
            .join("pleamar")
            .join(stem)
            .join("state")
            .join("config.json")
    }

    // — --print-path : un chemin par ligne, config puis projection ; le stem
    //   de l'environnement est honoré (défaut « island »).
    #[test]
    fn print_path_lignes_exactes_stem_honore() {
        let _verrou = verrou_env();
        let banc = banc("print-path");
        let config_str = banc.join("config").to_str().unwrap().to_owned();
        let data_str = banc.join("data").to_str().unwrap().to_owned();
        let _env = RestaurateurEnv::nouveau(&[
            ("XDG_CONFIG_HOME", Some(config_str.as_str())),
            ("XDG_DATA_HOME", Some(data_str.as_str())),
            ("ISLANSIA_SCENE_STEM", None),
        ]);
        let attendu_config = banc.join("config").join("islansia").join("config.json");
        let attendu_island = chemin_projete(&banc, "island");

        // Sans cible : les DEUX chemins, un par ligne.
        let (code, sortie, erreurs) = capte(&["--print-path"]);
        assert_eq!(code, Some(0), "{erreurs}");
        let lignes: Vec<PathBuf> = sortie.lines().map(PathBuf::from).collect();
        assert_eq!(lignes, vec![attendu_config.clone(), attendu_island.clone()]);

        // Cible unique.
        let (code, sortie, _) = capte(&["--print-path", "config"]);
        assert_eq!(code, Some(0));
        assert_eq!(PathBuf::from(sortie.trim()), attendu_config);
        let (code, sortie, _) = capte(&["--print-path", "projection"]);
        assert_eq!(code, Some(0));
        assert_eq!(PathBuf::from(sortie.trim()), attendu_island);

        // Le stem de l'environnement redirige la projection (réfonte
        // Vitreus, M19) — jamais le config_path de l'app.
        std::env::set_var("ISLANSIA_SCENE_STEM", "vitreus-island");
        let (code, sortie, _) = capte(&["--print-path", "projection"]);
        assert_eq!(code, Some(0));
        assert_eq!(
            PathBuf::from(sortie.trim()),
            chemin_projete(&banc, "vitreus-island")
        );
        // Le chemin print retourne la cible config INTACTE sous stem changé.
        let (code, sortie, _) = capte(&["--print-path", "config"]);
        assert_eq!(code, Some(0));
        assert_eq!(PathBuf::from(sortie.trim()), attendu_config);

        // Stem invalide : refus typé, rc 2, rien d'imprimé.
        std::env::set_var("ISLANSIA_SCENE_STEM", "../hostile");
        let (code, sortie, erreurs) = capte(&["--print-path", "projection"]);
        assert_eq!(code, Some(2));
        assert!(sortie.is_empty());
        assert!(erreurs.contains("stem"), "{erreurs}");

        // --config explicite : imprimé tel quel (c'est sa raison d'être).
        std::env::remove_var("ISLANSIA_SCENE_STEM");
        let (code, sortie, _) = capte(&["--print-path", "config", "--config", "/tmp/essai.json"]);
        assert_eq!(code, Some(0));
        assert_eq!(sortie.trim(), "/tmp/essai.json");

        // Fuite impossible : print-path n'écrit RIEN.
        assert!(!attendu_config.exists());
        assert!(!attendu_island.exists());
    }

    // — --apply bout-en-bout dans un banc isolé : chaîne complète
    //   chargement → application → save_atomic → projection ; les
    //   vérifications se font sur le texte JSON exact (format pprint
    //   `«clé»: valeur`), sans dépendance de test.
    #[test]
    fn apply_bout_en_bout_ecrit_config_et_projection() {
        let _verrou = verrou_env();
        let banc = banc("apply-complet");
        let config_str = banc.join("config").to_str().unwrap().to_owned();
        let data_str = banc.join("data").to_str().unwrap().to_owned();
        let _env = RestaurateurEnv::nouveau(&[
            ("XDG_CONFIG_HOME", Some(config_str.as_str())),
            ("XDG_DATA_HOME", Some(data_str.as_str())),
            ("ISLANSIA_SCENE_STEM", None),
        ]);
        let chemin_config = banc.join("config").join("islansia").join("config.json");
        let chemin_projection = chemin_projete(&banc, "island");

        // Aucune configuration existante : c'est la par défaut qui fait foi,
        // la chaîne écrit les DEUX fichiers et ne touche aucun autre champ.
        let (code, sortie, erreurs) = capte(&[
            "--apply",
            "glass-mix=60",
            "audio-volume=25%",
            "brightness-level=%0.48",
        ]);
        assert_eq!(code, Some(0), "{erreurs}");
        assert!(sortie.contains("enregistrée"), "{sortie}");

        let texte_config = std::fs::read_to_string(&chemin_config).unwrap();
        assert!(
            texte_config.contains("\"glass_mix\": 0.6"),
            "{texte_config}"
        );
        assert!(
            texte_config.contains("\"audio_volume\": 0.25"),
            "{texte_config}"
        );
        assert!(
            texte_config.contains("\"brightness_level\": 0.48"),
            "{texte_config}"
        );
        assert!(
            !texte_config.contains("null"),
            "aucun null : {texte_config}"
        );
        assert!(texte_config.contains("\"schema_version\": 1"));

        let texte_projection = std::fs::read_to_string(&chemin_projection).unwrap();
        assert!(
            texte_projection.contains("\"glass_mix\": 0.6"),
            "{texte_projection}"
        );
        assert!(texte_projection.contains("\"audio_volume\": 0.25"));
        assert!(texte_projection.contains("\"brightness_level\": 0.48"));
        assert!(texte_projection.contains("\"panel_variant\": \"a\""));
        assert!(texte_projection.contains("\"resting\": 0.5"));

        // Fusion : sur une configuration existante RICHE, un --apply
        // partiel préserve EXACTEMENT ce qu'il ne fournit pas.
        std::fs::write(
            &chemin_config,
            concat!(
                "{\n",
                "  \"schema_version\": 1,\n",
                "  \"panel_variant\": \"b\",\n",
                "  \"island\": {\"opacity\": {\"resting\": 0.35}},\n",
                "  \"glass_mix\": 0.9\n",
                "}"
            ),
        )
        .unwrap();
        let (code, _, erreurs) = capte(&["--apply", "brightness-level=%0.2"]);
        assert_eq!(code, Some(0), "{erreurs}");
        let texte_fusion = std::fs::read_to_string(&chemin_config).unwrap();
        assert!(
            texte_fusion.contains("\"glass_mix\": 0.9"),
            "{texte_fusion}"
        );
        assert!(texte_fusion.contains("\"panel_variant\": \"b\""));
        assert!(texte_fusion.contains("\"resting\": 0.35"));
        assert!(
            texte_fusion.contains("\"brightness_level\": 0.2"),
            "{texte_fusion}"
        );
        let texte_projection = std::fs::read_to_string(&chemin_projection).unwrap();
        assert!(
            texte_projection.contains("\"glass_mix\": 0.9"),
            "{texte_projection}"
        );
        assert!(texte_projection.contains("\"brightness_level\": 0.2"));
    }

    // — Configuration existante invalide : bloquée, jamais écrasée (rc 3).
    #[test]
    fn apply_config_existante_invalide_bloquee_rc3() {
        let _verrou = verrou_env();
        let banc = banc("apply-invalide");
        let config_str = banc.join("config").to_str().unwrap().to_owned();
        let data_str = banc.join("data").to_str().unwrap().to_owned();
        let _env = RestaurateurEnv::nouveau(&[
            ("XDG_CONFIG_HOME", Some(config_str.as_str())),
            ("XDG_DATA_HOME", Some(data_str.as_str())),
            ("ISLANSIA_SCENE_STEM", None),
        ]);
        let chemin_config = banc.join("config").join("islansia").join("config.json");
        let chemin_projection = chemin_projete(&banc, "island");
        std::fs::create_dir_all(chemin_config.parent().unwrap()).unwrap();
        std::fs::write(&chemin_config, r#"{"schema_version": 99}"#).unwrap();

        let (code, sortie, erreurs) = capte(&["--apply", "glass-mix=60"]);
        assert_eq!(code, Some(3), "{erreurs}");
        assert!(
            erreurs.contains("configuration existante invalide")
                && erreurs.contains("écriture bloquée"),
            "{erreurs}"
        );
        assert!(sortie.is_empty());
        // Le fichier fautif reste EN L'ÉTAT ; aucune projection n'est sortie.
        assert_eq!(
            std::fs::read_to_string(&chemin_config).unwrap(),
            r#"{"schema_version": 99}"#
        );
        assert!(!chemin_projection.exists());
    }

    // — Échec disque à l'enregistrement (rc 4) : le dossier de config est
    //   un fichier régulier — create_dir_all refuse, rien d'écrit.
    #[test]
    fn apply_echec_disque_rc4_et_projection_absente() {
        let _verrou = verrou_env();
        let banc = banc("apply-disque");
        let config_str = banc.join("config").to_str().unwrap().to_owned();
        let data_str = banc.join("data").to_str().unwrap().to_owned();
        let _env = RestaurateurEnv::nouveau(&[
            ("XDG_CONFIG_HOME", Some(config_str.as_str())),
            ("XDG_DATA_HOME", Some(data_str.as_str())),
            ("ISLANSIA_SCENE_STEM", None),
        ]);
        let faux_dossier = banc.join("config").join("islansia");
        std::fs::create_dir_all(faux_dossier.parent().unwrap()).unwrap();
        std::fs::write(&faux_dossier, "pas un dossier").unwrap();

        let (code, sortie, erreurs) = capte(&["--apply", "glass-mix=60"]);
        assert_eq!(code, Some(4), "{erreurs}");
        assert!(erreurs.contains("échec d'enregistrement"), "{erreurs}");
        assert!(sortie.is_empty());
        // Aucune projection ne suit un enregistrement raté.
        assert!(
            !banc.join("data").join("pleamar").exists(),
            "projection tentée après échec d'enregistrement"
        );
    }

    // — Projection ratée APRÈS enregistrement : rc 4, mais le message
    //   menti honnêtement dit que la configuration EST tombée au disque.
    #[test]
    fn apply_projection_echouee_rc4_message_honnete() {
        let _verrou = verrou_env();
        let banc = banc("apply-projection-echec");
        let config_str = banc.join("config").to_str().unwrap().to_owned();
        let data_str = banc.join("data").to_str().unwrap().to_owned();
        let _env = RestaurateurEnv::nouveau(&[
            ("XDG_CONFIG_HOME", Some(config_str.as_str())),
            ("XDG_DATA_HOME", Some(data_str.as_str())),
            ("ISLANSIA_SCENE_STEM", None),
        ]);
        // La base de données des scènes est un FICHIER : toute écriture de
        // projection y échoue, l'enregistrement lui réussit.
        std::fs::create_dir_all(banc.join("config").join("islansia")).unwrap();
        std::fs::write(banc.join("data"), "pas un dossier").unwrap();

        let (code, _, erreurs) = capte(&["--apply", "glass-mix=60"]);
        assert_eq!(code, Some(4), "{erreurs}");
        assert!(
            erreurs.contains("configuration enregistrée")
                && erreurs.contains("projection vers l'île échouée"),
            "{erreurs}"
        );
        // LE fichier config.json est bien écrit ; l'échec ne porte que la
        // diffusion vers l'île.
        assert!(banc
            .join("config")
            .join("islansia")
            .join("config.json")
            .exists());
    }

    // — Clé inconnue : liste des clés connues, argument jamais recopié.
    #[test]
    fn cle_inconnue_liste_les_cles_et_ne_recopie_pas() {
        let (code, _, erreurs) = capte(&["--apply", "verre=50"]);
        assert_eq!(code, Some(2));
        assert!(erreurs.contains("glass-mix, audio-volume, brightness-level"));
        assert!(!erreurs.contains("verre"), "argument recopié : {erreurs}");
    }

    // — Stem de l'environnement partagé par --apply et --print-path : la
    //   projection écrite par --apply est exactement le chemin que
    //   --print-path annonce, et la scène par défaut ne voit rien.
    #[test]
    fn apply_et_print_path_partagent_le_stem() {
        let _verrou = verrou_env();
        let banc = banc("apply-stem");
        let config_str = banc.join("config").to_str().unwrap().to_owned();
        let data_str = banc.join("data").to_str().unwrap().to_owned();
        let _env = RestaurateurEnv::nouveau(&[
            ("XDG_CONFIG_HOME", Some(config_str.as_str())),
            ("XDG_DATA_HOME", Some(data_str.as_str())),
            ("ISLANSIA_SCENE_STEM", Some("vitreus-island")),
        ]);
        let (code, _, erreurs) = capte(&["--apply", "glass-mix=60"]);
        assert_eq!(code, Some(0), "{erreurs}");
        let projete = chemin_projete(&banc, "vitreus-island");
        let contenu = std::fs::read_to_string(&projete).unwrap();
        assert!(contenu.contains("\"glass_mix\": 0.6"), "{contenu}");
        assert!(
            !banc.join("data").join("pleamar").join("island").exists(),
            "fuite vers la scène par défaut"
        );
        let (code, sortie_path, _) = capte(&["--print-path", "projection"]);
        assert_eq!(code, Some(0));
        assert_eq!(PathBuf::from(sortie_path.trim()), projete);
    }
}
