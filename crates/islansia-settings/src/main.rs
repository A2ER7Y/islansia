#![forbid(unsafe_code)]

use iced::widget::{button, checkbox, column, container, row, scrollable, text, Column};
use iced::{executor, Application, Command, Element, Length, Settings, Theme};
use islansia_core::capability::{CompositorKind, ALL_CAPABILITIES};
use islansia_core::config::IslansiaConfig;
use islansia_core::detection::DetectionReport;
use std::path::PathBuf;
use std::process::Command as ProcessCommand;

fn main() -> iced::Result {
    SettingsApp::run(Settings::with_flags(Flags::from_args()))
}

#[derive(Debug, Default)]
struct Flags {
    config_path: Option<PathBuf>,
    page: Option<Page>,
}

impl Flags {
    fn from_args() -> Self {
        let mut args = std::env::args_os().skip(1);
        let mut config_path = None;
        let mut page = None;
        while let Some(argument) = args.next() {
            if argument == "--config" {
                config_path = args.next().map(PathBuf::from);
            } else if argument == "--page" {
                page = args.next().and_then(|value| match value.to_str()? {
                    "general" => Some(Page::General),
                    "privacy" => Some(Page::Privacy),
                    "compositor" => Some(Page::Compositor),
                    "advanced" => Some(Page::Advanced),
                    _ => None,
                });
            }
        }
        Self { config_path, page }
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
        let Flags { config_path, page } = flags;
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
                    self.status = "Enregistrement refusé : la configuration existante est invalide."
                        .to_owned();
                } else {
                    match self.config.save_atomic(&self.config_path) {
                        Ok(()) => self.status = "Configuration enregistrée.".to_owned(),
                        Err(error) => {
                            self.status = format!("Échec d’enregistrement : {error}")
                        }
                    }
                }
            }
            Message::OpenKdeSettings => {
                if self.detection.compositor == CompositorKind::KdePlasma {
                    self.status = match ProcessCommand::new("systemsettings").spawn() {
                        Ok(_) => "Paramètres natifs KDE demandés, sans écriture par Islansia."
                            .to_owned(),
                        Err(_) => "Application System Settings introuvable.".to_owned(),
                    };
                }
            }
        }
        Command::none()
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
