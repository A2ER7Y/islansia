#![forbid(unsafe_code)]

use iced::widget::{button, checkbox, column, container, row, scrollable, text, Column};
use iced::{
    executor, subscription, window, Application, Command, Element, Event, Length, Settings,
    Subscription, Theme,
};
use islansia_core::capability::{CompositorKind, ALL_CAPABILITIES};
use islansia_core::config::IslansiaConfig;
use islansia_core::detection::DetectionReport;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command as ProcessCommand;
use std::sync::atomic::{AtomicBool, Ordering};

const USAGE: &str =
    "usage : islansia-settings [--config FICHIER] [--page general|privacy|compositor|advanced]";
const CARTE_DU_COMPOSITEUR: &str = "MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE";

/// Une fermeture sans cette demande vient d’un affichage perdu, pas de l’utilisateur.
static FERMETURE_DEMANDEE: AtomicBool = AtomicBool::new(false);
/// La variable posée ici n’est pas transmise aux programmes que l’application lance.
static CARTE_IMPOSEE_ICI: AtomicBool = AtomicBool::new(false);

fn main() -> iced::Result {
    let flags = match Flags::parse(std::env::args_os().skip(1)) {
        Ok(flags) if flags.help => {
            println!("{USAGE}");
            return Ok(());
        }
        Ok(flags) => flags,
        Err(message) => {
            eprintln!("islansia-settings: {message}\n{USAGE}");
            std::process::exit(2);
        }
    };
    if choisir_la_carte_du_compositeur(|nom| std::env::var_os(nom)) {
        std::env::set_var(CARTE_DU_COMPOSITEUR, "1");
        CARTE_IMPOSEE_ICI.store(true, Ordering::SeqCst);
    }
    let resultat = SettingsApp::run(Settings {
        exit_on_close_request: false,
        ..Settings::with_flags(flags)
    });
    if resultat.is_ok() && !FERMETURE_DEMANDEE.load(Ordering::SeqCst) {
        eprintln!(
            "islansia-settings: la fenêtre s’est fermée sans demande de fermeture : l’affichage a \
             échoué ou le compositeur s’est arrêté. Cause fréquente : une carte graphique autre \
             que celle qui affiche l’écran."
        );
        std::process::exit(1);
    }
    resultat
}

/// iced 0.7 prend la carte « économe » : sur une machine à deux cartes, ce n’est pas forcément
/// celle du compositeur, qui refuse alors les images. La couche Vulkan de sélection de Mesa
/// n’expose plus que la carte de l’écran ; sans cette couche, la variable reste sans effet.
/// Un choix explicite de l’utilisateur (`MESA_VK_DEVICE_SELECT*`) est respecté.
fn choisir_la_carte_du_compositeur(variable: impl Fn(&str) -> Option<OsString>) -> bool {
    variable("MESA_VK_DEVICE_SELECT").is_none() && variable(CARTE_DU_COMPOSITEUR).is_none()
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Flags {
    config_path: Option<PathBuf>,
    page: Option<Page>,
    help: bool,
}

impl Flags {
    /// Un argument absent, inconnu ou répété est refusé : sans cela, `--config` sans fichier
    /// ouvrirait la configuration réelle et une page inconnue afficherait une autre page.
    /// Les messages ne recopient jamais l’argument, qui peut être un chemin.
    fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, String> {
        let mut flags = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            if argument == "--config" {
                let value = arguments
                    .next()
                    .filter(|value| !value.to_string_lossy().starts_with("--"))
                    .ok_or("--config exige un fichier")?;
                if flags.config_path.replace(PathBuf::from(value)).is_some() {
                    return Err("--config est donné deux fois".to_owned());
                }
            } else if argument == "--page" {
                let page = match arguments.next().as_ref().and_then(|value| value.to_str()) {
                    Some("general") => Page::General,
                    Some("privacy") => Page::Privacy,
                    Some("compositor") => Page::Compositor,
                    Some("advanced") => Page::Advanced,
                    _ => return Err("page absente ou inconnue".to_owned()),
                };
                if flags.page.replace(page).is_some() {
                    return Err("--page est donné deux fois".to_owned());
                }
            } else if argument == "--help" || argument == "-h" {
                flags.help = true;
            } else {
                return Err("argument inconnu".to_owned());
            }
        }
        Ok(flags)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Privacy,
    Compositor,
    Advanced,
}

#[derive(Debug, Clone)]
enum Message {
    Navigate(Page),
    IslandEnabled(bool),
    ReducedMotion(bool),
    SafeArea(bool),
    SpectrumEnabled(bool),
    SpectrumBands(u8),
    DockEnabled(bool),
    ClipboardHistory(bool),
    ClearClipboardOnLock(bool),
    MaskMediaOnLock(bool),
    MaskLyricsOnLock(bool),
    MaskNotificationsOnLock(bool),
    MediaEnabled(bool),
    LyricsEnabled(bool),
    ResetGeometry,
    Save,
    OpenKdeSettings,
    CloseRequested,
}

struct SettingsApp {
    config: IslansiaConfig,
    config_path: PathBuf,
    detection: DetectionReport,
    page: Page,
    editable: bool,
    status: String,
}

impl Application for SettingsApp {
    type Executor = executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = Flags;

    fn new(flags: Self::Flags) -> (Self, Command<Self::Message>) {
        let Flags {
            config_path, page, ..
        } = flags;
        let config_path = config_path.unwrap_or_else(default_config_path);
        let (config, editable, status) = if config_path.exists() {
            match IslansiaConfig::load(&config_path) {
                Ok(config) => (config, true, "Configuration chargée.".to_owned()),
                Err(_) => (
                    IslansiaConfig::default(),
                    false,
                    "Configuration existante invalide : écriture bloquée pour préserver le fichier."
                        .to_owned(),
                ),
            }
        } else {
            (
                IslansiaConfig::default(),
                true,
                "Nouvelle configuration : rien ne sera écrit avant Enregistrer.".to_owned(),
            )
        };
        (
            Self {
                config,
                config_path,
                detection: DetectionReport::detect(),
                page: page.unwrap_or(Page::General),
                editable,
                status,
            },
            Command::none(),
        )
    }

    fn title(&self) -> String {
        "Islansia — Paramètres".to_owned()
    }

    fn theme(&self) -> Self::Theme {
        Theme::Dark
    }

    fn update(&mut self, message: Self::Message) -> Command<Self::Message> {
        match message {
            Message::Navigate(page) => self.page = page,
            Message::IslandEnabled(value) => self.config.island.enabled = value,
            Message::ReducedMotion(value) => self.config.island.animation.reduced_motion = value,
            Message::SafeArea(value) => self.config.island.geometry.safe_area = value,
            Message::SpectrumEnabled(value) => self.config.island.spectrum.enabled = value,
            Message::SpectrumBands(value) => self.config.island.spectrum.bands = value,
            Message::DockEnabled(value) => self.config.dock.enabled = value,
            Message::ClipboardHistory(value) => self.config.privacy.clipboard_history = value,
            Message::ClearClipboardOnLock(value) => {
                self.config.privacy.clear_clipboard_on_lock = value
            }
            Message::MaskMediaOnLock(value) => self.config.privacy.mask_media_on_lock = value,
            Message::MaskLyricsOnLock(value) => self.config.privacy.mask_lyrics_on_lock = value,
            Message::MaskNotificationsOnLock(value) => {
                self.config.privacy.mask_notifications_on_lock = value
            }
            Message::MediaEnabled(value) => self.config.media.enabled = value,
            Message::LyricsEnabled(value) => self.config.media.lyrics_enabled = value,
            Message::ResetGeometry => self.config.reset_geometry(),
            Message::Save => {
                if !self.editable {
                    self.status =
                        "Enregistrement refusé : la configuration existante est invalide."
                            .to_owned();
                } else {
                    match self.config.save_atomic(&self.config_path) {
                        Ok(()) => self.status = "Configuration enregistrée.".to_owned(),
                        Err(error) => self.status = format!("Échec d’enregistrement : {error}"),
                    }
                }
            }
            Message::OpenKdeSettings => {
                if self.detection.compositor == CompositorKind::KdePlasma {
                    let mut system_settings = ProcessCommand::new("systemsettings");
                    if CARTE_IMPOSEE_ICI.load(Ordering::SeqCst) {
                        system_settings.env_remove(CARTE_DU_COMPOSITEUR);
                    }
                    self.status = match system_settings.spawn() {
                        Ok(_) => {
                            "Paramètres natifs KDE demandés, sans écriture par Islansia.".to_owned()
                        }
                        Err(_) => "Application System Settings introuvable.".to_owned(),
                    };
                }
            }
            Message::CloseRequested => {
                FERMETURE_DEMANDEE.store(true, Ordering::SeqCst);
                return window::close();
            }
        }
        Command::none()
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        subscription::events_with(|event, _| match event {
            Event::Window(window::Event::CloseRequested) => Some(Message::CloseRequested),
            _ => None,
        })
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let navigation = row![
            nav_button("Général", Page::General, self.page),
            nav_button("Confidentialité", Page::Privacy, self.page),
            nav_button("Compositeur", Page::Compositor, self.page),
            nav_button("Avancé", Page::Advanced, self.page),
        ]
        .spacing(8);
        let content = match self.page {
            Page::General => self.general_view(),
            Page::Privacy => self.privacy_view(),
            Page::Compositor => self.compositor_view(),
            Page::Advanced => self.advanced_view(),
        };
        let save = if self.editable {
            button(text("Enregistrer")).on_press(Message::Save)
        } else {
            button(text("Enregistrement bloqué"))
        };
        let layout = column![
            text("Islansia").size(32),
            navigation,
            scrollable(content).height(Length::Fill),
            text(&self.status),
            save,
        ]
        .spacing(18)
        .padding(24)
        .width(Length::Fill);
        container(layout)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

impl SettingsApp {
    fn general_view(&self) -> Column<'_, Message> {
        let bands = row![text("Bandes du spectre")].spacing(8);
        let bands = [4, 8, 16].into_iter().fold(bands, |row, count| {
            row.push(button(text(count.to_string())).on_press(Message::SpectrumBands(count)))
        });
        column![
            text("Île et dock").size(24),
            checkbox(
                "Activer l’île",
                self.config.island.enabled,
                Message::IslandEnabled,
            ),
            checkbox(
                "Réduire les animations",
                self.config.island.animation.reduced_motion,
                Message::ReducedMotion,
            ),
            checkbox(
                "Respecter la safe-area",
                self.config.island.geometry.safe_area,
                Message::SafeArea,
            ),
            checkbox(
                "Activer le spectre",
                self.config.island.spectrum.enabled,
                Message::SpectrumEnabled,
            ),
            bands,
            checkbox(
                "Activer le dock",
                self.config.dock.enabled,
                Message::DockEnabled,
            ),
            checkbox(
                "Activer les données média",
                self.config.media.enabled,
                Message::MediaEnabled,
            ),
            checkbox(
                "Activer les paroles",
                self.config.media.lyrics_enabled,
                Message::LyricsEnabled,
            ),
        ]
        .spacing(12)
    }

    fn privacy_view(&self) -> Column<'_, Message> {
        column![
            text("Confidentialité").size(24),
            checkbox(
                "Historique du presse-papiers (désactivé par défaut)",
                self.config.privacy.clipboard_history,
                Message::ClipboardHistory,
            ),
            checkbox(
                "Purger le presse-papiers au verrouillage",
                self.config.privacy.clear_clipboard_on_lock,
                Message::ClearClipboardOnLock,
            ),
            checkbox(
                "Masquer les médias au verrouillage",
                self.config.privacy.mask_media_on_lock,
                Message::MaskMediaOnLock,
            ),
            checkbox(
                "Masquer les paroles au verrouillage",
                self.config.privacy.mask_lyrics_on_lock,
                Message::MaskLyricsOnLock,
            ),
            checkbox(
                "Masquer les notifications au verrouillage",
                self.config.privacy.mask_notifications_on_lock,
                Message::MaskNotificationsOnLock,
            ),
        ]
        .spacing(12)
    }

    fn compositor_view(&self) -> Column<'_, Message> {
        let mut capabilities = column![
            text("Compositeur et capacités").size(24),
            text(format!(
                "Cible détectée : {} — état du support : {:?}",
                self.detection.compositor.as_str(),
                self.detection.capabilities.support
            )),
            text("Unknown n’autorise aucun contrôle natif ni succès supposé."),
        ]
        .spacing(12);
        for capability in ALL_CAPABILITIES {
            capabilities = capabilities.push(text(format!(
                "{capability:?} : {:?}",
                self.detection.capabilities.state(capability)
            )));
        }
        if self.detection.compositor == CompositorKind::KdePlasma {
            capabilities = capabilities.push(
                button(text("Ouvrir System Settings (autorité native KDE)"))
                    .on_press(Message::OpenKdeSettings),
            );
        }
        capabilities
    }

    fn advanced_view(&self) -> Column<'_, Message> {
        column![
            text("Avancé et secours").size(24),
            text("Les plugins et mods installés restent régis par leurs manifestes et leur activation explicite."),
            text("Aucune mise à jour automatique, restauration système ou écriture de configuration native n’est déclenchée ici."),
            button(text("Réinitialiser uniquement la géométrie"))
                .on_press(Message::ResetGeometry),
        ]
        .spacing(12)
    }
}

fn nav_button(label: &str, page: Page, current: Page) -> iced::widget::Button<'_, Message> {
    let button = button(text(label));
    if page == current {
        button
    } else {
        button.on_press(Message::Navigate(page))
    }
}

fn default_config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("islansia").join("config.json")
}

#[cfg(test)]
mod tests {
    use super::{choisir_la_carte_du_compositeur, Flags, Page, CARTE_DU_COMPOSITEUR};
    use std::ffi::OsString;
    use std::path::PathBuf;

    #[test]
    fn carte_du_compositeur_sauf_choix_explicite() {
        assert!(choisir_la_carte_du_compositeur(|_| None));
        for variable in ["MESA_VK_DEVICE_SELECT", CARTE_DU_COMPOSITEUR] {
            assert!(!choisir_la_carte_du_compositeur(|nom| {
                (nom == variable).then(|| OsString::from("10de:2f04"))
            }));
        }
    }

    fn analyser(arguments: &[&str]) -> Result<Flags, String> {
        Flags::parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn sans_argument_page_generale_et_chemin_par_defaut() {
        assert_eq!(analyser(&[]), Ok(Flags::default()));
    }

    #[test]
    fn configuration_et_chaque_page_acceptees() {
        for (nom, page) in [
            ("general", Page::General),
            ("privacy", Page::Privacy),
            ("compositor", Page::Compositor),
            ("advanced", Page::Advanced),
        ] {
            assert_eq!(
                analyser(&["--config", "/tmp/essai.json", "--page", nom]),
                Ok(Flags {
                    config_path: Some(PathBuf::from("/tmp/essai.json")),
                    page: Some(page),
                    help: false,
                })
            );
        }
    }

    #[test]
    fn config_sans_fichier_refusee() {
        assert!(analyser(&["--config"]).is_err());
        assert!(analyser(&["--config", "--page", "general"]).is_err());
    }

    #[test]
    fn page_absente_ou_inconnue_refusee() {
        assert!(analyser(&["--page"]).is_err());
        assert!(analyser(&["--page", "inconnue"]).is_err());
        assert!(analyser(&["--page", "General"]).is_err());
    }

    #[test]
    fn argument_inconnu_ou_repete_refuse_sans_recopier_l_argument() {
        for arguments in [
            &["--pgae", "general"][..],
            &["--config", "a.json", "--config", "b.json"],
            &["--page", "general", "--page", "privacy"],
            &["/chemin/prive/secret.json"],
        ] {
            let erreur = analyser(arguments).unwrap_err();
            assert!(
                !erreur.contains("prive") && !erreur.contains(".json"),
                "{erreur}"
            );
        }
    }

    #[test]
    fn aide_demandee() {
        assert!(analyser(&["--help"]).unwrap().help);
    }
}
