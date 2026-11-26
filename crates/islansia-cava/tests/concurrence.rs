//! Tests d'intégration P2-1 (concurrence, passe 33) : le BINAIRE réel du pont
//! est lancé comme enfant de sonde — jamais l'île réelle ni un vrai CAVA :
//! - `XDG_RUNTIME_DIR` redirigé vers le bac à sable du test (le répertoire
//!   privé `$SABLE/islansia-cava/pont` est alors celui du test, jamais le
//!   runtime de la session) ;
//! - `ISLANSIA_CAVA_OUTPUT` pointe dans le bac à sable ;
//! - `ISLANSIA_CAVA_PROGRAM` pointe un FAUX cava (script sh : dormeur pour
//!   tenir le pont vivant, muet pour n'écrire aucune trame).
//!
//! Prouvé ici, au niveau processus :
//!   C1 conflit       — 2 ponts sur la même sortie : le second refuse (code 6)
//!                      SANS toucher à colors.json ni créer sa conf ;
//!   C2 crash         — kill -9 du pont : le verrou noyau est libéré, un
//!                      second pont démarre immédiatement et RÉCLAME les
//!                      résidus (conf du pid mort balayée, verrou repris
//!                      in-place : contenu réécrit au nouveau pid) ;
//!   C3 signaux       — SIGTERM puis SIGINT : le pont meurt « tué par le
//!                      signal » ET son répertoire privé ne garde ni conf,
//!                      ni temporaire (le fichier verrou reste : fixture
//!                      jamais déliée, porte le pid du titulaire mort) ;
//!   C4 indépendance  — deux sorties DISTINCTES : deux ponts vivent en même
//!                      temps (le verrou est par cible, pas global), puis
//!                      chacun se nettoie à son SIGTERM.

#![cfg(unix)]

use std::io::Write as _;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Chemin du binaire réel du pont, construit par cargo avant les tests.
fn binaire_pont() -> &'static str {
    env!("CARGO_BIN_EXE_islansia-cava")
}

/// Bac à sable d'un test : un dossier temporaire par test, jamais le runtime
/// réel ($XDG_RUNTIME_DIR du pont enfant pointe ICI).
struct Sable {
    racine: PathBuf,
}

impl Sable {
    fn nouveau(tag: &str) -> Self {
        let racine = std::env::temp_dir().join(format!(
            "islansia-cava-test-{}-proc-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&racine);
        std::fs::create_dir_all(&racine).unwrap();
        Self { racine }
    }

    /// Répertoire privé du pont enfant (construit depuis $XDG_RUNTIME_DIR).
    fn prive(&self) -> PathBuf {
        self.racine.join("islansia-cava/pont")
    }

    fn sortie(&self) -> PathBuf {
        self.racine.join("colors.json")
    }
}

impl Drop for Sable {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.racine);
    }
}

/// Faux cava DORMEUR : ignore `-p <conf>`, reste muet et vivant 8 s (borné —
/// les orphelins éventuels meurent seuls) → le pont tient son verrou sans
/// jamais écrire de trame.
fn faux_cava_dormeur(sable: &Sable) -> PathBuf {
    let script = sable.racine.join("faux-cava-dormeur");
    ecrire_script_executable(&script, "#!/bin/sh\nexec sleep 8\n");
    script
}

fn ecrire_script_executable(chemin: &Path, contenu: &str) {
    let mut fichier = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o755)
        .open(chemin)
        .unwrap();
    fichier.write_all(contenu.as_bytes()).unwrap();
    drop(fichier);
    let mut perms = std::fs::metadata(chemin).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(chemin, perms).unwrap();
}

/// Lance le pont RÉEL avec les trois surcharges de sonde (jamais le runtime
/// réel) ; stderr capturé pour diagnostic en cas d'échec.
fn lancer_pont(sable: &Sable, faux_cava: &Path, journal: &str) -> Command {
    let mut commande = Command::new(binaire_pont());
    commande
        .env("XDG_RUNTIME_DIR", &sable.racine)
        .env("ISLANSIA_CAVA_OUTPUT", sable.sortie())
        .env("ISLANSIA_CAVA_PROGRAM", faux_cava)
        .stdout(Stdio::null())
        .stderr(
            std::fs::OpenOptions::new() // réutilisé par spawn → Stdio::from
                .create(true)
                .truncate(true)
                .write(true)
                .open(sable.racine.join(journal))
                .map(std::process::Stdio::from)
                .unwrap(),
        );
    commande
}

/// Attends qu'un fichier commençant par `prefixe` apparaisse dans `dossier`.
fn attendre_fichier(dossier: &Path, prefixe: &str, limite: Duration) -> Option<PathBuf> {
    let debut = Instant::now();
    while debut.elapsed() < limite {
        if let Ok(entrees) = std::fs::read_dir(dossier) {
            for entree in entrees.flatten() {
                let nom = entree.file_name();
                if nom.to_string_lossy().starts_with(prefixe) {
                    return Some(entree.path());
                }
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    None
}

/// Liste les confs du répertoire privé du pont.
fn confs(prive: &Path) -> Vec<String> {
    std::fs::read_dir(prive)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entree| {
            let nom = entree.file_name().to_string_lossy().into_owned();
            (nom.starts_with("cava-") && nom.ends_with(".conf")).then_some(nom)
        })
        .collect()
}

/// Le fichier verrou du pont enfant (motif pont-*.lock) et son contenu.
fn verrou_de(prive: &Path) -> Option<(PathBuf, String)> {
    std::fs::read_dir(prive)
        .into_iter()
        .flatten()
        .flatten()
        .find_map(|entree| {
            let chemin = entree.path();
            let nom = entree.file_name().to_string_lossy().into_owned();
            if nom.starts_with("pont-") && nom.ends_with(".lock") {
                Some((
                    chemin.clone(),
                    std::fs::read_to_string(&chemin).unwrap_or_default(),
                ))
            } else {
                None
            }
        })
}

/// Tue les enfants (faux cava) d'un pont pour ne pas laisser d'orphelins.
fn tuer_enfants(pid_pont: u32) {
    let _ = Command::new("pkill")
        .args(["-KILL", "-P", &pid_pont.to_string()])
        .status();
}

/// Envoie un signal POSIX au pont (libc est une dépendance régulière du crate).
fn signaler(pid: u32, sig: libc::c_int) {
    assert_eq!(unsafe { libc::kill(pid as libc::pid_t, sig) }, 0);
}

/// C1 — conflit : le second pont sur la même sortie refuse en 6, sans écrire.
#[test]
fn conflit_meme_sortie_le_second_refuse_en_6_sans_rien_ecrire() {
    let sable = Sable::nouveau("conflit");
    let dormeur = faux_cava_dormeur(&sable);

    let mut titulaire = lancer_pont(&sable, &dormeur, "journal-titulaire.log")
        .spawn()
        .unwrap();
    let pid_titulaire = titulaire.id();
    let conf_titulaire = attendre_fichier(
        &sable.prive(),
        &format!("cava-{pid_titulaire}-"),
        Duration::from_secs(5),
    )
    .expect("le titulaire a écrit sa conf dans le répertoire privé");

    // Le second pont (sortie IDENTIQUE) : refus immédiat, code typé 6.
    let sortie_refus = lancer_pont(&sable, Path::new("/bin/true"), "journal-refus.log")
        .status()
        .expect("le second pont s'exécute");
    assert_eq!(
        sortie_refus.code(),
        Some(6),
        "le second pont refuse proprement (EXIT_PONT_DEJA_ACTIF)"
    );
    let journal = std::fs::read_to_string(sable.racine.join("journal-refus.log")).unwrap();
    assert!(
        journal.contains("déjà actif"),
        "le message de refus nomme la cause : {journal}"
    );
    assert!(
        !sable.sortie().exists(),
        "le refus n'a RIEN écrit (colors.json intact, d'autant que le titulaire muet n'en a pas écrit)"
    );
    assert_eq!(
        confs(&sable.prive()),
        vec![conf_titulaire
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()],
        "le pont refusé n'a pas créé sa conf (refus AVANT toute écriture)"
    );
    let (_, contenu) = verrou_de(&sable.prive()).expect("verrou présent");
    assert_eq!(
        contenu.trim(),
        pid_titulaire.to_string(),
        "le verrou porte toujours le pid du TITULAIRE (jamais touché par le refus)"
    );

    // Arrêt propre du titulaire : SIGTERM → mort par signal + nettoyage.
    signaler(pid_titulaire, libc::SIGTERM);
    let statut = titulaire.wait().unwrap();
    tuer_enfants(pid_titulaire);
    assert_eq!(
        std::os::unix::process::ExitStatusExt::signal(&statut),
        Some(libc::SIGTERM),
        "mort « tué par le signal » (statut honnête)"
    );
    assert!(
        confs(&sable.prive()).is_empty(),
        "après SIGTERM du titulaire : plus aucune conf"
    );
    let (_, contenu) = verrou_de(&sable.prive()).expect("verrou = fixture persistante");
    assert_eq!(
        contenu.trim(),
        pid_titulaire.to_string(),
        "le verrou n'est jamais délié (analyse de course) et porte le dernier pid"
    );
    assert!(
        !sable.sortie().exists(),
        "aucun colors.json n'a jamais été écrit (faux cava muet)"
    );
}

/// C2 — crash : kill -9 du pont, verrou libéré par le NOYAU, relance immédiate
/// possible et résidus réclamés au démarrage suivant.
#[test]
fn kill_9_libere_le_verrou_et_la_relance_reclame_les_residus() {
    let sable = Sable::nouveau("kill9");
    let dormeur = faux_cava_dormeur(&sable);

    let mut premier = lancer_pont(&sable, &dormeur, "journal-premier.log")
        .spawn()
        .unwrap();
    let pid1 = premier.id();
    let conf1 = attendre_fichier(
        &sable.prive(),
        &format!("cava-{pid1}-"),
        Duration::from_secs(5),
    )
    .expect("le premier pont tient le verrou et a écrit sa conf");

    // kill -9 (Command::kill = SIGKILL) puis récolte : le pid disparaît de
    // /proc — AUCUN code du pont ne peut courir (le point exact du test).
    premier.kill().unwrap();
    premier.wait().unwrap();
    assert!(
        conf1.exists(),
        "résidu SIGKILL documenté : la conf reste (aucun gestionnaire ne peut courir)"
    );

    // Relance IMMÉDIATE sur la même sortie : le flock a été libéré par le
    // noyau (fd O_CLOEXEC — le faux cava enfant n'a pas hérité) → le second
    // pont démarre et reste vivant (un refus aurait quitté en <1 s).
    let dormeur2 = faux_cava_dormeur(&sable);
    let mut second = lancer_pont(&sable, &dormeur2, "journal-second.log")
        .spawn()
        .unwrap();
    let pid2 = second.id();
    attendre_fichier(
        &sable.prive(),
        &format!("cava-{pid2}-"),
        Duration::from_secs(5),
    )
    .expect("le second pont a acquis le verrou libéré par le kill -9");
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        second.try_wait().unwrap().is_none(),
        "le second pont est VIVANT : le verrou du crash n'a pas bloqué la relance"
    );

    // Réclamation des résidus par le balayage de démarrage du second pont :
    // la conf du pid1 mort est retirée ; le verrou est repris IN-PLACE
    // (même fichier, contenu réécrit au pid du nouveau titulaire).
    assert!(
        !conf1.exists(),
        "résidu du pid mort réclamé au démarrage du suivant"
    );
    let (_, contenu) = verrou_de(&sable.prive()).expect("verrou repris in-place");
    assert_eq!(
        contenu.trim(),
        pid2.to_string(),
        "le verrou (MÊME fichier) porte désormais le pid du second pont"
    );

    // Arrêt propre du second pont + orphelins bornés.
    signaler(pid2, libc::SIGTERM);
    let statut = second.wait().unwrap();
    tuer_enfants(pid1);
    tuer_enfants(pid2);
    assert_eq!(
        std::os::unix::process::ExitStatusExt::signal(&statut),
        Some(libc::SIGTERM)
    );
    assert!(
        confs(&sable.prive()).is_empty(),
        "SIGTERM du second : confs nettoyées"
    );
}

/// C3 — signaux : SIGTERM et SIGINT (ctrl-c) nettoyent conf et tmp et meurent
/// « tués par le signal ».
#[test]
fn sigterm_et_sigint_nettoient_conf_et_tmp() {
    for (tag, sig) in [("sigterm", libc::SIGTERM), ("sigint", libc::SIGINT)] {
        let sable = Sable::nouveau(tag);
        let dormeur = faux_cava_dormeur(&sable);
        let mut pont = lancer_pont(&sable, &dormeur, "journal.log")
            .spawn()
            .unwrap();
        let pid = pont.id();
        let conf = attendre_fichier(
            &sable.prive(),
            &format!("cava-{pid}-"),
            Duration::from_secs(5),
        )
        .expect("pont vivant : conf présente");

        signaler(pid, sig);
        let statut = pont.wait().unwrap();
        tuer_enfants(pid);
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&statut),
            Some(sig),
            "{tag} : mort « tué par le signal » après le nettoyage"
        );
        assert!(!conf.exists(), "{tag} : conf retirée par le gestionnaire");
        let tmp = sable.racine.join(format!(".colors.json.{pid}.tmp"));
        assert!(!tmp.exists(), "{tag} : temporaire de sortie retiré");
        assert!(
            confs(&sable.prive()).is_empty(),
            "{tag} : répertoire privé sans conf orpheline"
        );
        let (_, contenu) = verrou_de(&sable.prive()).expect("{tag} : verrou = fixture");
        assert_eq!(
            contenu.trim(),
            pid.to_string(),
            "{tag} : verrou jamais délié, porte le pid du titulaire mort"
        );
        assert!(
            !sable.sortie().exists(),
            "{tag} : aucun colors.json écrit (faux cava muet, jamais d'EOF)"
        );
    }
}

/// C4 — indépendance : deux sorties DISTINCTES → deux ponts VIVANTS en même
/// temps (verrou par cible), chacun se nettoie à son SIGTERM.
#[test]
fn sorties_distinctes_deux_ponts_vivent_en_parallele() {
    let sable_a = Sable::nouveau("multi-a");
    let sable_b = Sable::nouveau("multi-b");
    let dormeur_a = faux_cava_dormeur(&sable_a);
    let dormeur_b = faux_cava_dormeur(&sable_b);

    let mut pont_a = lancer_pont(&sable_a, &dormeur_a, "journal-a.log")
        .spawn()
        .unwrap();
    let mut pont_b = lancer_pont(&sable_b, &dormeur_b, "journal-b.log")
        .spawn()
        .unwrap();
    let pid_a = pont_a.id();
    let pid_b = pont_b.id();
    attendre_fichier(
        &sable_a.prive(),
        &format!("cava-{pid_a}-"),
        Duration::from_secs(5),
    )
    .expect("pont A vivant (sortie A)");
    attendre_fichier(
        &sable_b.prive(),
        &format!("cava-{pid_b}-"),
        Duration::from_secs(5),
    )
    .expect("pont B vivant (sortie B) — pas de verrou global");
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        pont_a.try_wait().unwrap().is_none() && pont_b.try_wait().unwrap().is_none(),
        "deux ponts sur deux sorties distinctes vivent EN MÊME TEMPS"
    );

    for (pont, pid, sable, tag) in [
        (&mut pont_a, pid_a, &sable_a, "A"),
        (&mut pont_b, pid_b, &sable_b, "B"),
    ] {
        signaler(pid, libc::SIGTERM);
        let statut = pont.wait().unwrap();
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&statut),
            Some(libc::SIGTERM),
            "{tag} : SIGTERM propre"
        );
        assert!(
            confs(&sable.prive()).is_empty(),
            "{tag} : répertoire privé nettoyé par le gestionnaire"
        );
        tuer_enfants(pid);
    }
}
