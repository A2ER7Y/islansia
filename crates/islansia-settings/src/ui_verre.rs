//! La palette et les styles « verre » de l'app Paramètres (refonte Vitreus).
//!
//! Les tokens sont recopiés SANS RETOUCHE du fichier suivi du dépôt Vitreus
//! (`palette.default.plm`, copie de travail `vitreus-edit`) ; la palette
//! vivante `palette.plm`, réécrite par la logique Iris, n'est pas la source
//! (elle dépend du fond d'écran). Libellés du fichier lui-même :
//!
//! | token    | hex       | rôle annoncé par `palette.default.plm`                     |
//! |----------|-----------|------------------------------------------------------------|
//! | `ink`    | `#f5f7f5` | texte, icônes et surcouches claires                        |
//! | `faint`  | `#c2c7cc` | texte secondaire                                           |
//! | `mint`   | `#9ed6bd` | l'accent                                                   |
//! | `mintlo` | `#6cbc9c` | l'accent, plus profond : début du remplissage d'un curseur |
//! | `minthi` | `#dcf8ec` | l'accent, plus clair : la fin de ce remplissage            |
//! | `onmint` | `#10161a` | texte et marques posés sur l'accent                        |
//! | `tint`   | `#1b2127` | le verre                                                   |
//! | `panel`  | `#161a1f` | une carte solide                                           |
//! | `deep`   | `#0b0e11` | pistes enfoncées et ombres                                 |
//! | `off`    | `#3a4048` | interrupteur éteint, remplissage discret                   |
//! | `alert`  | `#ef4444` | urgent, fermer, discret                                    |
//! | `wink`   | `#e1e0e0` | l'écriture des widgets de bureau sur le fond d'écran       |
//!
//! Aucun token `obsidian`, `veil` ni `ring` n'existe dans la palette
//! réelle : le fond des cartes est `panel`/`tint`, les pistes enfoncées
//! sont `deep`, comme le fichier lui-même l'annonce.
//!
//! Technique iced 0.7 : chaque widget porte son style PAR INJECTION d'une
//! feuille de stylesheet maison (`iced::theme::Container::Custom(
//! Box<dyn container::StyleSheet>)` et cousins — la version épinglée
//! n'accepte PAS de fermeture directe dans `.style()`, elle encapsule un
//! `dyn StyleSheet<Style = Theme>`). Le thème de l'application reste
//! `iced::Theme` : aucune signature de l'app ne bouge, toutes les pages et
//! tous les messages restent en place.

use std::rc::Rc;

use iced::widget::{
    button, checkbox, column, container, horizontal_rule, pick_list, row, rule, scrollable, slider,
    text, text_input,
};
use iced::{application, overlay, Background, Color, Element, Length, Theme};

/// Les tokens, codés une fois, testés une fois (hexadécimaux recopiés).
pub mod palette {
    use iced::Color;
    /// texte, icônes et surcouches claires.
    pub const INK: u32 = 0xf5f7f5;
    /// texte secondaire.
    pub const FAINT: u32 = 0xc2c7cc;
    /// l'accent.
    pub const MINT: u32 = 0x9ed6bd;
    /// l'accent, plus profond : début du remplissage d'un curseur.
    pub const MINTLO: u32 = 0x6cbc9c;
    /// l'accent, plus clair : la fin de ce remplissage.
    pub const MINTHI: u32 = 0xdcf8ec;
    /// texte et marques posés sur l'accent.
    pub const ONMINT: u32 = 0x10161a;
    /// le verre.
    pub const TINT: u32 = 0x1b2127;
    /// une carte solide.
    pub const PANEL: u32 = 0x161a1f;
    /// pistes enfoncées et ombres.
    pub const DEEP: u32 = 0x0b0e11;
    /// interrupteur éteint, remplissage discret.
    pub const OFF: u32 = 0x3a4048;
    /// urgent, fermer, discret.
    pub const ALERT: u32 = 0xef4444;
    /// l'écriture des widgets de bureau sur le fond d'écran.
    pub const WINK: u32 = 0xe1e0e0;

    /// Un token hexadécimal en [`Color`] : `0xRRGGBB`, opaque.
    pub fn couleur(token: u32) -> Color {
        couleur_alpha(token, 1.0)
    }

    /// Un token hexadécimal en [`Color`] avec un voile d'alpha (0..1) :
    /// les couches du verre vivent de ces alphas, jamais d'une nouvelle
    /// couleur inventée.
    pub fn couleur_alpha(token: u32, alpha: f32) -> Color {
        Color {
            r: (((token >> 16) & 0xff) as f32) / 255.0,
            g: (((token >> 8) & 0xff) as f32) / 255.0,
            b: ((token & 0xff) as f32) / 255.0,
            a: alpha.clamp(0.0, 1.0),
        }
    }
}

use palette::couleur;
use palette::couleur_alpha;

use crate::verre_preview::{pilule_composee, POIDS_RAMPE};

// — Feuilles de stylesheet — le look Vitreus, pas le style iced par défaut.

/// Le fond de la fenêtre : deep, le sol en ombre de la palette.
pub struct FondVerre;

impl application::StyleSheet for FondVerre {
    type Style = Theme;

    fn appearance(&self, _style: &Theme) -> application::Appearance {
        application::Appearance {
            background_color: couleur(palette::DEEP),
            text_color: couleur(palette::INK),
        }
    }
}

/// Une carte solide des pages : panel posé sur deep, filet discret.
pub struct CarteVerre;

impl container::StyleSheet for CarteVerre {
    type Style = Theme;

    fn appearance(&self, _style: &Theme) -> container::Appearance {
        container::Appearance {
            text_color: None,
            background: Some(Background::Color(couleur(palette::PANEL))),
            border_radius: 14.0,
            border_width: 1.0,
            border_color: couleur_alpha(palette::FAINT, 0.22),
        }
    }
}

/// Une couche de la pilule de prévisualisation : fond et bordure déjà
/// composés par [`crate::verre_preview`], le peintre n'a plus qu'à poser.
pub struct CouchePilule {
    /// Couleur de fond (opaque, composée).
    pub fond: Color,
    /// Couleur de bordure (l'alpha 0.0 raye la bordure).
    pub bordure: Color,
    /// Rayon des coins (px).
    pub rayon: f32,
}

impl container::StyleSheet for CouchePilule {
    type Style = Theme;

    fn appearance(&self, _style: &Theme) -> container::Appearance {
        container::Appearance {
            text_color: None,
            background: Some(Background::Color(self.fond)),
            border_radius: self.rayon,
            border_width: if self.bordure.a > 0.0 { 1.4 } else { 0.0 },
            border_color: self.bordure,
        }
    }
}

/// Un bouton : sobre posé, lumineux au survol ; la page courante est une
/// pastille mint qui se dévoile avec la pulsation (`intensite` : 0..1).
pub struct BoutonVerre {
    pub actif: bool,
    pub intensite: f32,
}

impl button::StyleSheet for BoutonVerre {
    type Style = Theme;

    fn active(&self, _style: &Theme) -> button::Appearance {
        if self.actif {
            return button::Appearance {
                shadow_offset: iced::Vector::default(),
                background: Some(Background::Color(couleur_alpha(
                    palette::MINT,
                    (0.35 + 0.57 * self.intensite.clamp(0.0, 1.0)) as f32,
                ))),
                border_radius: 10.0,
                border_width: 1.0,
                border_color: couleur_alpha(palette::MINT, 0.5),
                text_color: couleur(palette::ONMINT),
            };
        }
        button::Appearance {
            shadow_offset: iced::Vector::default(),
            background: None,
            border_radius: 10.0,
            border_width: 1.0,
            border_color: Color::TRANSPARENT,
            text_color: couleur(palette::FAINT),
        }
    }

    fn hovered(&self, style: &Theme) -> button::Appearance {
        let actif = self.active(style);
        if self.actif {
            button::Appearance {
                background: Some(Background::Color(couleur(palette::MINTHI))),
                ..actif
            }
        } else {
            button::Appearance {
                background: Some(Background::Color(couleur_alpha(palette::TINT, 0.85))),
                border_color: couleur_alpha(palette::MINT, 0.35),
                text_color: couleur(palette::INK),
                ..actif
            }
        }
    }

    fn pressed(&self, style: &Theme) -> button::Appearance {
        button::Appearance {
            background: Some(Background::Color(couleur(if self.actif {
                palette::MINT
            } else {
                palette::TINT
            }))),
            ..self.hovered(style)
        }
    }

    fn disabled(&self, style: &Theme) -> button::Appearance {
        let actif = self.active(style);
        let est_actif = self.actif;
        button::Appearance {
            background: actif.background,
            border_color: if est_actif {
                actif.border_color
            } else {
                Color::TRANSPARENT
            },
            text_color: couleur_alpha(palette::FAINT, if est_actif { 1.0 } else { 0.55 }),
            ..actif
        }
    }
}

/// Curseur du verre : piste enfoncée deep, remplissage mint, poignée mint
/// à halo minthi (le ring lumineux du bout), survol éclaté et poignée qui
/// gagne du halo pendant la prise en main.
pub struct CurseurVerre;

impl slider::StyleSheet for CurseurVerre {
    type Style = Theme;

    fn active(&self, _style: &Theme) -> slider::Appearance {
        slider::Appearance {
            rail_colors: (couleur(palette::MINT), couleur(palette::DEEP)),
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 9.0 },
                color: couleur(palette::MINT),
                border_width: 2.5,
                border_color: couleur(palette::MINTHI),
            },
        }
    }

    fn hovered(&self, style: &Theme) -> slider::Appearance {
        let repos = self.active(style);
        slider::Appearance {
            handle: slider::Handle {
                color: couleur(palette::MINTHI),
                border_color: couleur_alpha(palette::MINT, 0.85),
                ..repos.handle
            },
            ..repos
        }
    }

    fn dragging(&self, style: &Theme) -> slider::Appearance {
        let survole = self.hovered(style);
        slider::Appearance {
            handle: slider::Handle {
                border_width: 4.0,
                ..survole.handle
            },
            ..survole
        }
    }
}

/// Checkbox du verre : boîte deep au relief discret, coche mint ; cochée,
/// la boîte se remplit de mint avec la marque posée dessus (onmint).
pub struct CaseVerre;

impl checkbox::StyleSheet for CaseVerre {
    type Style = Theme;

    fn active(&self, _style: &Theme, is_checked: bool) -> checkbox::Appearance {
        if is_checked {
            checkbox::Appearance {
                background: Background::Color(couleur(palette::MINT)),
                checkmark_color: couleur(palette::ONMINT),
                border_radius: 5.0,
                border_width: 1.0,
                border_color: couleur(palette::MINT),
                text_color: Some(couleur(palette::INK)),
            }
        } else {
            checkbox::Appearance {
                background: Background::Color(couleur(palette::DEEP)),
                checkmark_color: couleur(palette::MINT),
                border_radius: 5.0,
                border_width: 1.0,
                border_color: couleur_alpha(palette::FAINT, 0.45),
                text_color: Some(couleur(palette::INK)),
            }
        }
    }

    fn hovered(&self, style: &Theme, is_checked: bool) -> checkbox::Appearance {
        let mut repos = self.active(style, is_checked);
        if !is_checked {
            repos.border_color = couleur_alpha(palette::MINT, 0.7);
        }
        repos
    }
}

/// Champ de saisie du verre : fond enfoncé deep, filet qui s'allume en
/// mint à la prise de focus.
pub struct SaisieVerre;

impl text_input::StyleSheet for SaisieVerre {
    type Style = Theme;

    fn active(&self, _style: &Theme) -> text_input::Appearance {
        text_input::Appearance {
            background: Background::Color(couleur(palette::DEEP)),
            border_radius: 10.0,
            border_width: 1.0,
            border_color: couleur_alpha(palette::FAINT, 0.30),
        }
    }

    fn focused(&self, style: &Theme) -> text_input::Appearance {
        let mut repos = self.active(style);
        repos.border_color = couleur(palette::MINT);
        repos.border_width = 1.25;
        repos
    }

    fn placeholder_color(&self, _style: &Theme) -> Color {
        couleur_alpha(palette::FAINT, 0.55)
    }

    fn value_color(&self, _style: &Theme) -> Color {
        couleur(palette::INK)
    }

    fn selection_color(&self, _style: &Theme) -> Color {
        couleur_alpha(palette::MINT, 0.35)
    }
}

/// Liste déroulante du verre : carte panel, au survol le filet s'allume.
pub struct ListeVerre;

impl pick_list::StyleSheet for ListeVerre {
    type Style = Theme;

    fn active(&self, _style: &Theme) -> pick_list::Appearance {
        pick_list::Appearance {
            text_color: couleur(palette::INK),
            placeholder_color: couleur_alpha(palette::FAINT, 0.55),
            handle_color: couleur(palette::FAINT),
            background: Background::Color(couleur(palette::PANEL)),
            border_radius: 10.0,
            border_width: 1.0,
            border_color: couleur_alpha(palette::FAINT, 0.30),
        }
    }

    fn hovered(&self, style: &Theme) -> pick_list::Appearance {
        let mut repos = self.active(style);
        repos.border_color = couleur_alpha(palette::MINT, 0.6);
        repos
    }
}

/// Le menu déroulant du verre : la ligne choisie devient une pastille mint.
pub struct MenuVerre;

impl overlay::menu::StyleSheet for MenuVerre {
    type Style = Theme;

    fn appearance(&self, _style: &Theme) -> overlay::menu::Appearance {
        overlay::menu::Appearance {
            text_color: couleur(palette::INK),
            background: Background::Color(couleur(palette::PANEL)),
            border_width: 1.0,
            border_radius: 10.0,
            border_color: couleur_alpha(palette::FAINT, 0.30),
            selected_text_color: couleur(palette::ONMINT),
            selected_background: Background::Color(couleur(palette::MINT)),
        }
    }
}

/// Barres de défilement du verre : invisibles à froid, un pouce discret
/// off quand on les touche du regard.
pub struct DefilementVerre;

impl scrollable::StyleSheet for DefilementVerre {
    type Style = Theme;

    fn active(&self, _style: &Theme) -> scrollable::Scrollbar {
        barre(palette::OFF, 0.55)
    }

    fn hovered(&self, _style: &Theme) -> scrollable::Scrollbar {
        barre(palette::OFF, 0.85)
    }

    fn active_horizontal(&self, _style: &Theme) -> scrollable::Scrollbar {
        barre(palette::OFF, 0.55)
    }

    fn hovered_horizontal(&self, _style: &Theme) -> scrollable::Scrollbar {
        barre(palette::OFF, 0.85)
    }
}

fn barre(token: u32, alpha: f32) -> scrollable::Scrollbar {
    scrollable::Scrollbar {
        background: None,
        border_radius: 4.0,
        border_width: 0.0,
        border_color: Color::TRANSPARENT,
        scroller: scrollable::Scroller {
            color: couleur_alpha(token, alpha),
            border_radius: 4.0,
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}

/// Filet discret entre deux sections d'une carte.
pub struct FiletVerre;

impl rule::StyleSheet for FiletVerre {
    type Style = Theme;

    fn appearance(&self, _style: &Theme) -> rule::Appearance {
        rule::Appearance {
            color: couleur_alpha(palette::FAINT, 0.25),
            width: 1,
            radius: 0.5,
            fill_mode: rule::FillMode::Full,
        }
    }
}

/// Filet d'accent sous l'en-tête : la signature mint de l'app.
pub struct FiletAccentVerre;

impl rule::StyleSheet for FiletAccentVerre {
    type Style = Theme;

    fn appearance(&self, _style: &Theme) -> rule::Appearance {
        rule::Appearance {
            color: couleur_alpha(palette::MINT, 0.35),
            width: 2,
            radius: 1.0,
            fill_mode: rule::FillMode::Full,
        }
    }
}

// — Textes : l'encre, le second aperçu, l'accent, l'alerte.

pub type TexteVerre<'a> = iced::widget::text::Text<'a>;

/// Titre (ink).
pub fn texte_ink<'a>(contenu: impl ToString) -> TexteVerre<'a> {
    text(contenu).style(iced::theme::Text::Color(couleur(palette::INK)))
}

/// Titre (ink), alias lisible pour les en-têtes de section.
pub fn titre<'a>(contenu: impl ToString) -> TexteVerre<'a> {
    texte_ink(contenu)
}

/// Texte secondaire (faint).
pub fn legende<'a>(contenu: impl ToString) -> TexteVerre<'a> {
    text(contenu).style(iced::theme::Text::Color(couleur(palette::FAINT)))
}

/// Texte d'accent (mint).
pub fn accent<'a>(contenu: impl ToString) -> TexteVerre<'a> {
    text(contenu).style(iced::theme::Text::Color(couleur(palette::MINT)))
}

/// Texte d'alerte (alert).
pub fn alerte<'a>(contenu: impl ToString) -> TexteVerre<'a> {
    text(contenu).style(iced::theme::Text::Color(couleur(palette::ALERT)))
}

// — Constructeurs de widgets habillés, pour des vues courtes et homogènes.

/// Une carte : panel posé, coins doux, filet discret, marge intérieure.
pub fn carte<'a, Message: 'a>(
    interieur: Element<'a, Message>,
) -> iced::widget::container::Container<'a, Message> {
    container(interieur)
        .style(iced::theme::Container::Custom(Box::new(CarteVerre)))
        .padding(18)
        .width(Length::Fill)
}

/// Un bouton ordinaire du verre (Enregistrer, sondes, workspaces…).
pub fn bouton_verre<'a, Message: 'a>(
    interieur: impl Into<Element<'a, Message>>,
    au_press: Option<Message>,
) -> iced::widget::button::Button<'a, Message> {
    let bouton = button(interieur)
        .padding(8)
        .style(iced::theme::Button::Custom(Box::new(BoutonVerre {
            actif: false,
            intensite: 1.0,
        })));
    match au_press {
        Some(message) => bouton.on_press(message),
        None => bouton,
    }
}

/// La pastille de navigation : la page courante est un onglet mint qui se
/// dévoile avec la pulsation d'ouverture de page.
pub fn bouton_nav<'a, Message: Clone>(
    etiquette: &str,
    actif: bool,
    intensite: f64,
    au_press: Option<Message>,
) -> iced::widget::button::Button<'a, Message> {
    let bouton = button(
        text(etiquette).style(iced::theme::Text::Color(couleur(if actif {
            palette::ONMINT
        } else {
            palette::FAINT
        }))),
    )
    .padding(8)
    .style(iced::theme::Button::Custom(Box::new(BoutonVerre {
        actif,
        intensite: intensite as f32,
    })));
    match au_press {
        Some(message) => bouton.on_press(message),
        None => bouton,
    }
}

/// Curseur du verre : valeur u16 (l'unité de TOUS les curseurs du verre :
/// le pour cent 0..=100), style maison.
pub fn curseur_verre<'a, Message: 'a + Clone>(
    plage: std::ops::RangeInclusive<u16>,
    valeur: u16,
    au_changement: impl Fn(u16) -> Message + 'a,
) -> Element<'a, Message> {
    slider::Slider::new(plage, valeur, au_changement)
        .style(iced::theme::Slider::Custom(Box::new(CurseurVerre)))
        .into()
}

/// Checkbox du verre.
pub fn case_verre<'a, Message: 'a>(
    etiquete: impl Into<String>,
    cochee: bool,
    au_changement: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    checkbox(etiquete, cochee, au_changement)
        .style(iced::theme::Checkbox::Custom(Box::new(CaseVerre)))
        .into()
}

/// Champ de saisie du verre, largeur explicite.
pub fn saisie_verre<'a, Message: Clone + 'a>(
    marque: &str,
    valeur: &str,
    largeur: Length,
    au_changement: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    text_input(marque, valeur, au_changement)
        .width(largeur)
        .style(iced::theme::TextInput::Custom(Box::new(SaisieVerre)))
        .into()
}

/// Liste déroulante du verre.
pub fn liste_verre<'a, T: 'a + Clone + ToString + Eq + 'static, Message: 'a>(
    options: Vec<T>,
    selection: Option<T>,
    au_choix: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message> {
    pick_list(options, selection, au_choix)
        .style(iced::theme::PickList::Custom(
            Rc::new(ListeVerre),
            Rc::new(MenuVerre),
        ))
        .into()
}

/// Défilement du verre, hauteur explicite.
#[allow(dead_code)] // réservé au câblage des pages lors de la refonte.
pub fn defilement_verre<'a, Message: 'a>(
    contenu: Element<'a, Message>,
    hauteur: Length,
) -> Element<'a, Message> {
    scrollable(contenu)
        .height(hauteur)
        .style(iced::theme::Scrollable::Custom(Box::new(DefilementVerre)))
        .into()
}

/// Filet discret entre deux sections.
pub fn filet<Message: 'static>(epaisseur: u16) -> Element<'static, Message> {
    horizontal_rule(epaisseur)
        .style(iced::theme::Rule::Custom(Box::new(FiletVerre)))
        .into()
}

/// Filet d'accent de l'en-tête.
pub fn filet_accent<Message: 'static>(epaisseur: u16) -> Element<'static, Message> {
    horizontal_rule(epaisseur)
        .style(iced::theme::Rule::Custom(Box::new(FiletAccentVerre)))
        .into()
}

/// La pilule vivante : coque en verre (substrat + voile + liseré) et
/// rampe de réfraction à cinq bandes, composées par [`crate::verre_preview`]
/// sur le panel de la carte (le fond opaque derrière la pilule).
///
/// Aucune interaction ici : c'est un APERÇU — le curseur « Mix du verre »
/// fait vivre la pilule à distance, via le moteur d'aisée. Tout ce qui
/// compose la pilule est possédé en propre, l'élément rendu est 'static.
pub fn pilule<Message: 'static>(mix_affiche: f64) -> Element<'static, Message> {
    let composee = pilule_composee(mix_affiche.clamp(0.0, 1.0), couleur(palette::PANEL));
    let mut rampe = row![].spacing(0);
    for (poids, bande) in POIDS_RAMPE.iter().zip(composee.bandes.iter()) {
        rampe = rampe.push(
            container(column![])
                .style(iced::theme::Container::Custom(Box::new(CouchePilule {
                    fond: *bande,
                    bordure: Color::TRANSPARENT,
                    rayon: 0.0,
                })))
                .width(Length::FillPortion(*poids))
                .height(Length::Fill),
        );
    }
    container(
        container(rampe)
            .padding(10)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .style(iced::theme::Container::Custom(Box::new(CouchePilule {
        fond: composee.coque,
        bordure: composee.bordure,
        rayon: 18.0,
    })))
    .padding(6)
    .width(Length::Fill)
    .height(Length::Units(84))
    .into()
}

/// Un pad vertical discret (l'espacement à tailles fixes entre les
/// sections d'une carte est posé par la column parente).
#[allow(dead_code)] // rempli par le câblage des pages au fil de la refonte.
pub fn espace<Message: 'static>(hauteur: u16) -> Element<'static, Message> {
    iced::widget::Space::new(Length::Units(0), Length::Units(hauteur)).into()
}

// — Tests : les hexadécimaux recopiés de palette.default.plm et l'arsenal
// — minimal des styles ( constructions sans panic, valeurs connues).

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::button::StyleSheet as Boutons;
    use iced::widget::slider::StyleSheet as Curseurs;

    #[test]
    fn tokens_hexadecimaux_recopies_exactement() {
        // palette.default.plm, ligne à ligne — chaque valeur testée est la
        // LITTÉRALE du fichier suivi de Vitreus.
        assert_eq!(palette::INK, 0xf5f7f5);
        assert_eq!(palette::FAINT, 0xc2c7cc);
        assert_eq!(palette::MINT, 0x9ed6bd);
        assert_eq!(palette::MINTLO, 0x6cbc9c);
        assert_eq!(palette::MINTHI, 0xdcf8ec);
        assert_eq!(palette::ONMINT, 0x10161a);
        assert_eq!(palette::TINT, 0x1b2127);
        assert_eq!(palette::PANEL, 0x161a1f);
        assert_eq!(palette::DEEP, 0x0b0e11);
        assert_eq!(palette::OFF, 0x3a4048);
        assert_eq!(palette::ALERT, 0xef4444);
        assert_eq!(palette::WINK, 0xe1e0e0);
    }

    #[test]
    fn decodage_hex_en_canals_exact() {
        let menthe = couleur(palette::MINT);
        assert!((menthe.r * 255.0 - 158.0).abs() < 1.0);
        assert!((menthe.g * 255.0 - 214.0).abs() < 1.0);
        assert!((menthe.b * 255.0 - 189.0).abs() < 1.0);
        assert!((menthe.a - 1.0).abs() < 1e-6);
        // L'alpha est clampé : jamais de voile hors de [0, 1].
        assert!((couleur_alpha(palette::DEEP, -1.0).a - 0.0).abs() < 1e-6);
        assert!((couleur_alpha(palette::DEEP, 2.0).a - 1.0).abs() < 1e-6);
    }

    #[test]
    fn pastille_de_navigation_lit_son_etat() {
        let actif = BoutonVerre {
            actif: true,
            intensite: 0.0,
        };
        let plein = BoutonVerre {
            actif: true,
            intensite: 1.0,
        };
        let libre = BoutonVerre {
            actif: false,
            intensite: 0.0,
        };
        let fond_actif_debut = bouton_fond(&actif);
        let fond_actif_plein = bouton_fond(&plein);
        // La pulsation éclaircit la pastille sans jamais dépasser plein.
        assert!(fond_actif_plein.a > fond_actif_debut.a);
        assert!((fond_actif_plein.a - 0.92).abs() < 0.01);
        // Un onglet libre reste transparent, lisible en faint.
        assert!(bouton_fond(&libre) == Color::TRANSPARENT);
    }

    fn bouton_fond(bouton: &BoutonVerre) -> Color {
        match bouton.active(&Theme::Dark).background {
            Some(Background::Color(coleur)) => coleur,
            _ => Color::TRANSPARENT,
        }
    }

    #[test]
    fn curseurs_glass_portent_la_piste_et_le_halo() {
        let repos = CurseurVerre.active(&Theme::Dark);
        // Piste sombre (deep) et remplissage mint.
        assert!((repos.rail_colors.1.r - couleur(palette::DEEP).r).abs() < 1e-6);
        assert!((repos.rail_colors.0.g - couleur(palette::MINT).g).abs() < 1e-6);
        // Poignée mint à halo minthi ; au survol la poignée s'élclaire.
        assert!((repos.handle.border_color.g - couleur(palette::MINTHI).g).abs() < 1e-6);
        let survole = CurseurVerre.hovered(&Theme::Dark);
        assert!(survole.handle.color.g > repos.handle.color.g);
        // Pendant la prise en main, le halo S'ÉPAISSIT.
        let en_main = CurseurVerre.dragging(&Theme::Dark);
        assert!(en_main.handle.border_width > repos.handle.border_width);
    }
}
