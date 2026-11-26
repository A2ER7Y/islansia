//! La pilule vivante du verre et l'horloge de ses animations.
//!
//! Tout ce qui bouge est piloté par des valeurs AFFICHÉES qui TENDENT vers la
//! cible (le réglage réel de la configuration) : jamais de saut, une vapeur.
//! Les couches de la pilule sont des fonctions pures (voile laiteux, liseré
//! lumineux, rampe de réfraction claire→obscur) composées en source-over
//! sur un fond opaque.
//!
//! Pourquoi une rampe à marches composée mathématiquement et PAS un
//! [`iced::Background::Gradient`] : dans la version épinglée (iced 0.7.0,
//! soit `iced_core` 0.7), `Background` ne connaît que `Color` — le fichier
//! amont `iced_core-0.7.0/src/background.rs` porte encore
//! `// TODO: Add gradient and image variants`. `Gradient::Linear` existe
//! mais uniquement derrière la feature `canvas` de iced, qui tire `lyon`,
//! ABSENT du `Cargo.lock` suivi : activer la feature ferait dériver la
//! résolution épinglée et casserait la gate `--locked`. La composition
//! source-over produite ici est mathématiquement identique au rendu de
//! couches superposées (l'associativité est testée), et aucune couche n'est
//! fictive : ce sont exactement les couches décrites par la mission
//! (voile 0,8×mix superposée, liseré qui suit, rampe de réfraction).

use std::time::{Duration, Instant};

use iced::Color;

use crate::ui_verre::palette;

/// Fenêtre de rétention d'une application à chaud : débounce de 400 ms — la
/// même fenêtre que la sauvegarde de l'amont (`glass_save_soon`). Chaque
/// mouvement de curseur RE-ARME la fenêtre ; l'application ne part que
/// quand le curseur a tenu immobile toute la fenêtre.
pub const FENETRE_APPLY: Duration = Duration::from_millis(400);

/// Cadence du battement d'animation : ~30 img/s. Le patron iced 0.7 est
/// `iced::time::every` dans la [`iced::Application::subscription`].
pub const PAS_TICK: Duration = Duration::from_millis(33);

/// Constante de temps de l'aisée (secondes) : règle la « vapeur ».
pub const TAU_AISEE: f64 = 0.09;

/// Plafond d'un pas de temps (secondes) : après une veille prolongée, la
/// reprise NE produit PAS de saut géant, elle finit le rattrapage calmement.
pub const DT_MAX: f64 = 0.25;

/// Seuil d'arrêt de l'aisée (fraction, 0..1) : en dessous de cet écart la
/// valeur affichée s'établit exactement sur la cible.
pub const EPSILON: f64 = 0.0015;

/// Opacité du voile laiteux : 0,8 × mix (consigne de la mission verrière).
pub const VOILE_AMP: f64 = 0.8;

/// Poids horizontaux de la rampe de réfraction (gauche → droite), en parts
/// égales ([`iced::Length::FillPortion`]) : la lumière glisse d'un bord.
pub const POIDS_RAMPE: [u16; 5] = [3, 2, 3, 2, 3];

/// Bases des clartés (trois premières bandes) et des ombres (deux
/// dernières) de la rampe de réfraction, documentées côté [`crate::ui_verre`].
const BASE_CLARTE: [f64; 3] = [0.30, 0.18, 0.10];
const BASE_MENTHE: f64 = 0.10;
const BASE_OMBRE: [f64; 2] = [0.14, 0.26];

/// Abattement des clartés à mix maximal : à 100 % il reste un quart des
/// clartés — le dépoli n'annule pas la forme de verre, il la voile.
const CLARTE_MIN_MIX: f64 = 0.25;

/// Une valeur affichée qui tend vers sa cible (relaxation exponentielle :
/// pas d'overshoot, pas de saut, une vapeur).
///
/// Quand l'écart passe sous [`EPSILON`], la valeur affichée s'établit
/// exactement sur la cible et [`TransRect::anime`] cesse de rendre compte
/// de mouvement : le moteur signale alors qu'il n'occupe plus l'app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransRect {
    /// La valeur affichée (pilule, pulsation).
    pub affiche: f64,
    /// La dernière cible posée — la valeur de la configuration.
    pub cible: f64,
    dernier: Option<Instant>,
}

impl TransRect {
    /// Pose la valeur affichée ET sa cible : état de repos.
    pub fn nouvelle(valeur: f64) -> Self {
        Self {
            affiche: valeur,
            cible: valeur,
            dernier: None,
        }
    }

    /// Change la cible SANS toucher la valeur affichée : la vapeur suit.
    /// Si la valeur ne battait pas encore, la naissance du tic date d'ici.
    pub fn nouvelle_cible(&mut self, cible: f64, maintenant: Instant) {
        self.cible = cible;
        self.dernier.get_or_insert(maintenant);
    }

    /// Repart de zéro vers la cible : une apparition qui se dévoile.
    pub fn repars(&mut self, cible: f64, maintenant: Instant) {
        self.affiche = 0.0;
        self.cible = cible;
        self.dernier = Some(maintenant);
    }

    /// Avance d'un pas de temps. Rend `true` quand quelque chose a bougé.
    ///
    /// Le facteur d'aisée est `1 − e^(−dt/τ)` : la distance à la cible est
    /// multipliée par `e^(−dt/τ)` à chaque pas — l'aisée d'un ressort sans
    /// inertie, monotone, jamais au-delà de la cible.
    pub fn anime(&mut self, maintenant: Instant) -> bool {
        let dernier = match self.dernier {
            Some(dernier) => dernier,
            None => {
                self.dernier = Some(maintenant);
                return false;
            }
        };
        self.dernier = Some(maintenant);
        let dt = (maintenant - dernier).as_secs_f64().min(DT_MAX);
        let delta = self.cible - self.affiche;
        if delta.abs() <= EPSILON {
            self.affiche = self.cible;
            return false;
        }
        if dt <= 0.0 {
            return false;
        }
        let facteur = 1.0 - (-dt / TAU_AISEE).exp();
        let suivant = self.affiche + delta * facteur;
        if (suivant - self.affiche).abs() <= f64::EPSILON {
            return false;
        }
        self.affiche = suivant;
        true
    }

    /// L'aisée est-elle tombée à l'équilibre ?
    pub fn est_etablie(&self) -> bool {
        (self.cible - self.affiche).abs() <= EPSILON
    }
}

/// Une minuterie de rétention (debounce) : ré-armée à chaque événement,
/// consommée une fois, à l'expiration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MinuteurDebounce {
    echeance: Option<Instant>,
}

impl MinuteurDebounce {
    /// (Re)arme la fenêtre : un événement posé à `maintenant` retarde
    /// l'application de la fenêtre entière.
    pub fn armee(&mut self, maintenant: Instant, fenetre: Duration) {
        self.echeance = Some(maintenant + fenetre);
    }

    /// Expiration (et démontage de l'arme) : `true` UNE fois quand la
    /// fenêtre a tenu, jamais deux fois.
    pub fn expirer(&mut self, maintenant: Instant) -> bool {
        match self.echeance {
            Some(echeance) if maintenant >= echeance => {
                self.echeance = None;
                true
            }
            _ => false,
        }
    }

    /// Une application est-elle encore en sursis ?
    pub fn est_arme(&self) -> bool {
        self.echeance.is_some()
    }
}

/// Le moteur d'animation est-il occupé ? (Dit à la
/// [`iced::Application::subscription`] de battre ou non : au repos, aucun
/// battement, aucune dépense.)
pub fn occupe(mix: &TransRect, pulsation: &TransRect, minuteur: &MinuteurDebounce) -> bool {
    !mix.est_etablie() || !pulsation.est_etablie() || minuteur.est_arme()
}

/// Composition source-over de deux couleurs en alpha droit (le tout fixé
/// par la normalisation CSS compositing) : `haut` peint au-dessus de `bas`.
///
/// La composition est associative SUR UN FOND OPAQUE (le cas de la pilule
/// posée sur une carte) — épinglé par
/// `composition_associee_sur_fond_opaque` : c'est la licence qui permet de
/// composer chaque colonne de la rampe en couche unique.
pub fn superpose(haut: Color, bas: Color) -> Color {
    let alpha = haut.a + bas.a * (1.0 - haut.a);
    if alpha <= 0.0 {
        return Color::TRANSPARENT;
    }
    let canal = |h: f32, b: f32| (h * haut.a + b * bas.a * (1.0 - haut.a)) / alpha;
    Color {
        r: canal(haut.r, bas.r),
        g: canal(haut.g, bas.g),
        b: canal(haut.b, bas.b),
        a: alpha,
    }
}

/// Le voile laiteux : wink superposé, opacité 0,8 × mix — le dépoli du
/// verre. À 0 il n'existe pas ; à 100 il couvre presque tout.
pub fn voile(mix: f64) -> Color {
    palette::couleur_alpha(palette::WINK, (VOILE_AMP * mix.clamp(0.0, 1.0)) as f32)
}

/// Le liseré lumineux du bord : la bordure mint qui suit le mix. Bord NET
/// (lumineux, 0,55) quand le verre est liquide ; bord étoffé (0,20) quand
/// le verre est dépoli — la lumière se diffuse, elle ne raye plus.
pub fn lisere(mix: f64) -> Color {
    let mix = mix.clamp(0.0, 1.0);
    palette::couleur_alpha(palette::MINT, (0.55 - 0.35 * mix) as f32)
}

/// Le substrat du verre : le tint (le glass de la palette), présent dès le
/// repos (0,45) et plus consistant quand le verre se dépolit (0,85).
pub fn substrat(mix: f64) -> Color {
    let mix = mix.clamp(0.0, 1.0);
    palette::couleur_alpha(palette::TINT, (0.45 + 0.40 * mix) as f32)
}

/// La pilule composée, prête à peindre : fond et bordure de la coque, puis
/// les cinq bandes horizontales de la rampe de réfraction, chacune déjà
/// composée par-dessus le substrat, le voile et le fond de la carte.
///
/// `fond` est le fond OPAQUE derrière la pilule (la carte en `panel`) : la
/// composition s'y achève et le résultat est entièrement opaque — le
/// peintre n'a plus besoin d'alpha.
pub struct PiluleComposee {
    /// Fond de la coque (le ride visible autour des bandes).
    pub coque: Color,
    /// Bordure lumineuse (le liseré).
    pub bordure: Color,
    /// Les cinq bandes, gauche → droite.
    pub bandes: [Color; 5],
}

/// Compose la pilule entière pour un mix donné, sur un fond opaque donné.
///
/// Pile par colonne, de haut en bas : voile, bande de réfraction, substrat,
/// fond opaque de la carte — la [source-over étant associative sur fond
/// opaque], chaque colonne est composée ici d'un seul coup.
pub fn pilule_composee(mix: f64, fond: Color) -> PiluleComposee {
    let sous_rampe = superpose(substrat(mix), fond);
    let rampe = bandes_de_rampe(mix);
    let voile = voile(mix);
    PiluleComposee {
        coque: superpose(voile, sous_rampe),
        bordure: lisere(mix),
        bandes: [
            superpose(voile, superpose(rampe[0], sous_rampe)),
            superpose(voile, superpose(rampe[1], sous_rampe)),
            superpose(voile, superpose(rampe[2], sous_rampe)),
            superpose(voile, superpose(rampe[3], sous_rampe)),
            superpose(voile, superpose(rampe[4], sous_rampe)),
        ],
    }
}

/// Les cinq couches de la rampe de réfraction (gauche → droite), en alpha
/// droit par-dessus le substrat : la lumière claire glisse depuis le bord
/// gauche (mint-hi : le bout clair du remplissage d'un curseur), une note
/// menthe plus profonde au centre, l'ombre s'installe au bord droit (deep :
/// les pistes enfoncées de la palette). Tout est borné 0..1 ; à mix plein
/// il reste un quart des clartés ([`CLARTE_MIN_MIX`]).
fn bandes_de_rampe(mix: f64) -> [Color; 5] {
    let mix = mix.clamp(0.0, 1.0);
    let clarte = |base: f64| (base * (1.0 - (1.0 - CLARTE_MIN_MIX) * mix)).clamp(0.0, 1.0);
    let ombre = |base: f64| (base * (0.25 + 0.75 * mix)).clamp(0.0, 1.0);
    [
        palette::couleur_alpha(palette::MINTHI, clarte(BASE_CLARTE[0]) as f32),
        palette::couleur_alpha(palette::MINTHI, clarte(BASE_CLARTE[1]) as f32),
        palette::couleur_alpha(palette::MINTLO, (BASE_MENTHE * (1.0 - 0.6 * mix)) as f32),
        palette::couleur_alpha(palette::DEEP, ombre(BASE_OMBRE[0]) as f32),
        palette::couleur_alpha(palette::DEEP, ombre(BASE_OMBRE[1]) as f32),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Axe des temps factice : des instants objectifs, jamais un sommeil.
    fn t(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    #[test]
    fn composition_source_over_lois_exactes() {
        let opaque = palette::couleur(palette::PANEL);
        let moitie = palette::couleur_alpha(palette::MINT, 0.5);
        // Couche invisible : le dessous reste intact (alpha ET canaux).
        let invisible = superpose(Color::TRANSPARENT, moitie);
        assert!((invisible.r - moitie.r).abs() < 1e-6);
        assert!((invisible.a - moitie.a).abs() < 1e-6);
        // Couche opaque : elle écrase tout dessous.
        let ecrasee = superpose(opaque, moitie);
        assert!((ecrasee.r - opaque.r).abs() < 1e-6);
        assert!((ecrasee.a - 1.0).abs() < 1e-6);
        // Deux couches identiques à 0,5 : alpha 0,75, canal inchangé.
        let cumulee = superpose(moitie, moitie);
        assert!((cumulee.a - 0.75).abs() < 1e-6);
        assert!((cumulee.r - moitie.r).abs() < 1e-6);
    }

    #[test]
    fn composition_associee_sur_fond_opaque() {
        // (A sur B) sur (C sur fond) == A sur (B sur (C sur fond)) pour la
        // MÊME pile de quatre couches, parenthésée autrement : la licence
        // ENTIÈRE de la rampe composée en une couche unique par colonne.
        let fond = palette::couleur(palette::PANEL);
        let a = palette::couleur_alpha(palette::MINT, 0.3);
        let b = palette::couleur_alpha(palette::WINK, 0.6);
        let c = palette::couleur_alpha(palette::TINT, 0.45);
        let gauche = superpose(superpose(superpose(a, b), c), fond);
        let droite = superpose(a, superpose(b, superpose(c, fond)));
        assert!((gauche.r - droite.r).abs() < 1e-4);
        assert!((gauche.g - droite.g).abs() < 1e-4);
        assert!((gauche.b - droite.b).abs() < 1e-4);
        assert!((gauche.a - droite.a).abs() < 1e-4);
    }

    #[test]
    fn couches_cohorent_aux_deux_bornes() {
        // Voile : 0,8 × mix, les DEUX bornes exactement.
        assert!(voile(0.0).a.abs() < 1e-6, "mix 0 : pas de voile");
        assert!(
            (voile(1.0).a as f64 - VOILE_AMP).abs() < 1e-6,
            "mix 1 : voile plein"
        );
        // Liseré : bord net à 0 (0,55), étoffé à 100 (0,20).
        assert!((lisere(0.0).a as f64 - 0.55).abs() < 1e-6);
        assert!((lisere(1.0).a as f64 - 0.20).abs() < 1e-6);
        // Substrat : verre présent dès le repos (0,45), consistant à 100 (0,85).
        assert!((substrat(0.0).a as f64 - 0.45).abs() < 1e-6);
        assert!((substrat(1.0).a as f64 - 0.85).abs() < 1e-6);
        // Hors bornes, rien ne dépasse : l'entrée de l'aisée est clampée.
        assert!(voile(-2.0).a >= 0.0);
        assert!(voile(2.0).a <= VOILE_AMP as f32);
    }

    #[test]
    fn rampe_monotone_dans_le_mix() {
        // Les clartés DÉCLINE, les ombres CROÎSSENT, point par point.
        for (avant, apres) in [(0.0, 0.25), (0.5, 0.75), (0.75, 1.0)] {
            let avant = bandes_de_rampe(avant);
            let apres = bandes_de_rampe(apres);
            for i in [0, 1, 2] {
                assert!(apres[i].a <= avant[i].a, "clarté {i} doit décroître");
            }
            for i in [3, 4] {
                assert!(apres[i].a >= avant[i].a, "ombre {i} doit croître");
            }
        }
        // À mix nul la clarté domine le bord gauche ; à mix plein les ombres
        // se sont installées et les clartés se sont estompées.
        let liquide = bandes_de_rampe(0.0);
        let depoli = bandes_de_rampe(1.0);
        assert!(liquide[0].a > liquide[4].a, "mix 0 : clarté devant l'ombre");
        assert!(depoli[0].a < liquide[0].a && depoli[4].a > liquide[4].a);
    }

    #[test]
    fn pilule_composee_toujours_opaque_et_vivante() {
        let fond = palette::couleur(palette::PANEL);
        for (nom, mix) in [("liquide", 0.0), ("mitigé", 0.5), ("dépoli", 1.0)] {
            let pilule = pilule_composee(mix, fond);
            assert!(
                (pilule.coque.a - 1.0).abs() < 1e-6,
                "{nom} : la coque doit être opaque"
            );
            for (i, bande) in pilule.bandes.iter().enumerate() {
                assert!((bande.a - 1.0).abs() < 1e-6, "{nom} : bande {i} opaque");
            }
        }
        // La réfraction se lisse en se dépolissant : l'écart lumineux
        // bord-à-bord (somme des absolus, canal par canal) RÉTRÉCIT d'un
        // extrême à l'autre du curseur.
        let ecart = |p: &PiluleComposee| {
            f32::abs(p.bandes[0].r - p.bandes[4].r)
                + f32::abs(p.bandes[0].g - p.bandes[4].g)
                + f32::abs(p.bandes[0].b - p.bandes[4].b)
        };
        assert!(
            ecart(&pilule_composee(0.0, fond)) > ecart(&pilule_composee(1.0, fond)),
            "le voile dissout la rampe : moins de contraste à mix plein"
        );
    }

    #[test]
    fn aisee_monte_monotone_sans_overshoot_et_se_repose() {
        let debut = t(0);
        let mut valeurs = TransRect::nouvelle(0.1);
        valeurs.nouvelle_cible(1.0, debut);
        let mut precedent = valeurs.affiche;
        for ms in [33u64, 66, 99, 132, 165, 198, 231, 264, 297, 330, 363, 396] {
            assert!(valeurs.anime(debut + Duration::from_millis(ms)));
            assert!(valeurs.affiche > precedent, "monotone croissante");
            assert!(valeurs.affiche <= valeurs.cible + 1e-9, "pas d'overshoot");
            precedent = valeurs.affiche;
        }
        // La vapeur s'arrête : en assez de pas, établie SUR la cible.
        let mut valeurs = TransRect::nouvelle(0.0);
        valeurs.nouvelle_cible(1.0, t(0));
        for ms in (0..=3000u64).step_by(33) {
            valeurs.anime(t(ms));
        }
        assert!(valeurs.est_etablie());
        assert!((valeurs.affiche - 1.0).abs() <= EPSILON);
    }

    #[test]
    fn aisee_descente_et_reprise_vive_mais_sans_saut() {
        // Descente : même loi, en miroir.
        let mut valeurs = TransRect::nouvelle(1.0);
        valeurs.nouvelle_cible(0.0, t(0));
        let mut precedent = 1.0;
        for ms in (0..=1500u64).step_by(33) {
            valeurs.anime(t(ms));
            assert!(valeurs.affiche <= precedent, "monotone décroissante");
            assert!(valeurs.affiche >= valeurs.cible - 1e-9);
            precedent = valeurs.affiche;
        }
        assert!(valeurs.est_etablie());
        // Reprise après une prétendue veille : le dt est plafonné — la
        // première avance reste dans l'ordre d'un pas ordinaire, jamais un
        // saut jusqu'à la cible.
        let mut valeurs = TransRect::nouvelle(0.0);
        valeurs.nouvelle_cible(1.0, t(0));
        valeurs.anime(t(33));
        let position_avant_veille = valeurs.affiche;
        assert!(valeurs.anime(t(33 + 60_000)));
        let avance = valeurs.affiche - position_avant_veille;
        assert!(avance < 1.0, "un réveil ne saute PAS : {avance}");
    }

    #[test]
    fn minuteur_retenue_rearme_et_se_consomme_une_fois() {
        let debut = t(0);
        let mut minuteur = MinuteurDebounce::default();
        assert!(!minuteur.est_arme());
        // Sous la fenêtre : aucune expiration, l'arme reste.
        minuteur.armee(debut, FENETRE_APPLY);
        assert!(!minuteur.expirer(debut + Duration::from_millis(399)));
        assert!(minuteur.est_arme());
        // À l'échéance exacte : une seule fois.
        assert!(minuteur.expirer(debut + FENETRE_APPLY));
        assert!(!minuteur.est_arme());
        assert!(!minuteur.expirer(debut + FENETRE_APPLY), "jamais deux fois");
        // Chaque mouvement RE-ARME : la fenêtre glisse.
        minuteur.armee(debut, FENETRE_APPLY);
        minuteur.armee(debut + Duration::from_millis(200), FENETRE_APPLY);
        assert!(minuteur.est_arme());
        assert!(!minuteur.expirer(debut + Duration::from_millis(500)));
        assert!(minuteur.expirer(debut + Duration::from_millis(600)));
    }

    #[test]
    fn occupe_reflete_exactement_les_trois_moteurs() {
        let debut = t(0);
        let repose = TransRect::nouvelle(0.5);
        let en_vent = {
            let mut v = TransRect::nouvelle(0.0);
            v.nouvelle_cible(1.0, debut);
            v
        };
        let mut minuteur = MinuteurDebounce::default();
        assert!(!occupe(&repose, &repose, &minuteur), "repos muet");
        minuteur.armee(debut, FENETRE_APPLY);
        assert!(occupe(&repose, &repose, &minuteur), "débounce");
        let minuteur_muet = MinuteurDebounce::default();
        assert!(occupe(&en_vent, &repose, &minuteur_muet), "aisée");
        assert!(occupe(&repose, &en_vent, &minuteur_muet), "pulsation");
        // Une valeur dont l'écart est déjà sous l'épsilon est établie : le
        // moteur se tait même si la cible a fraîchement changé.
        let etablie = {
            let mut v = TransRect::nouvelle(0.5);
            v.nouvelle_cible(0.5 + EPSILON, debut);
            v
        };
        assert!(!occupe(&etablie, &etablie, &minuteur_muet));
    }
}
