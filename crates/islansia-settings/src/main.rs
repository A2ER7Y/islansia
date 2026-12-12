#![forbid(unsafe_code)]

use iced::widget::{
    button, checkbox, column, container, horizontal_rule, pick_list, row, scrollable, text,
    text_input, Column,
};
use iced::{
    executor, subscription, window, Application, Command, Element, Event, Length, Settings,
    Subscription, Theme,
};
use islansia_core::adapter::{CompositorSnapshot, Workspace};
use islansia_core::adapter_factory;
use islansia_core::capability::{Capability, CompositorKind, ALL_CAPABILITIES};
use islansia_core::config::IslansiaConfig;
use islansia_core::detection::DetectionReport;
use islansia_core::geometry::{
    compute_placement, Alignment as IslandAlignment, AttachMode, Edge, OutputInfo, OutputPolicy,
    SafeArea,
};
use islansia_core::projection;
use std::ffi::OsString;
use std::future;
use std::path::PathBuf;
use std::process::Command as ProcessCommand;
use std::sync::atomic::{AtomicBool, Ordering};

const USAGE: &str =
    "usage : islansia-settings [--config FICHIER] [--page general|privacy|compositor|advanced|theme]";
const CARTE_DU_COMPOSITEUR: &str = "MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE";

/// Une fermeture sans cette demande vient d’un affichage perdu, pas de l’utilisateur.
static FERMETURE_DEMANDEE: AtomicBool = AtomicBool::new(false);
/// Passée à `true` au premier appel de `update` : l’affichage a bien démarré.
static FENETRE_INITIALISEE: AtomicBool = AtomicBool::new(false);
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
        // Sortir avec un code d’erreur explicite quand la fenêtre n’a jamais
        // été affichée (aucun `update` reçu) : le wgpu/winit backend a échoué
        // en amont, iced retourne Ok(()) alors qu’il n’y a pas eu de fenêtre.
        if FENETRE_INITIALISEE.load(Ordering::SeqCst) {
            eprintln!("islansia-settings: note — la fenêtre était apparue au moins une fois.");
        }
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
                    Some("theme") => Page::Theme,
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
    Theme,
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
    OpenNativeAuthority,
    CloseRequested,
    ProbeNative,
    NativeProbed(NativeState),
    FocusWorkspace(String),
    // Géométrie et placement
    AttachSelected(AttachMode),
    EdgeSelected(Edge),
    AlignmentSelected(IslandAlignment),
    OutputPolicySelected(OutputPolicyChoice),
    MarginEdgeChanged(String),
    MarginLateralChanged(String),
    OffsetXChanged(String),
    OffsetYChanged(String),
    CompactWidthChanged(String),
    MinWidthChanged(String),
    MaxWidthChanged(String),
    CompactHeightChanged(String),
    ExpandedHeightChanged(String),
    RadiusChanged(String),
    BorderChanged(String),
    PaddingChanged(String),
    ExclusiveZoneChanged(String),
    // Opacité
    OpacityRestingChanged(String),
    OpacityActiveChanged(String),
    // Animation
    AnimationEnabled(bool),
    DurationScaleChanged(String),
    StaggerMsChanged(String),
    // Thème
    ThemeActiveChanged(String),
    HighContrast(bool),
    MinimumLuminanceChanged(String),
    MinimumContrastChanged(String),
    // Panneau notifications (lot 3)
    PanelVariantSelected(String),
    PanelLensPathChanged(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputPolicyChoice {
    Primary,
    All,
}

impl OutputPolicyChoice {
    fn to_policy(self) -> OutputPolicy {
        match self {
            OutputPolicyChoice::Primary => OutputPolicy::Primary,
            OutputPolicyChoice::All => OutputPolicy::All,
        }
    }

    fn from_policy(policy: &OutputPolicy) -> Option<Self> {
        match policy {
            OutputPolicy::Primary => Some(OutputPolicyChoice::Primary),
            OutputPolicy::All => Some(OutputPolicyChoice::All),
            _ => None,
        }
    }
}

/// Wrapper pour afficher une valeur de domaine avec une étiquette dans un [`PickList`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct Labeled<T> {
    value: T,
    label: &'static str,
}

impl<T> Labeled<T> {
    fn new(value: T, label: &'static str) -> Self {
        Self { value, label }
    }
}

impl<T> std::fmt::Display for Labeled<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

fn attach_options() -> Vec<Labeled<AttachMode>> {
    vec![
        Labeled::new(AttachMode::Attached, "Ancré"),
        Labeled::new(AttachMode::Detached, "Détaché"),
        Labeled::new(AttachMode::Auto, "Auto"),
    ]
}

fn edge_options() -> Vec<Labeled<Edge>> {
    vec![
        Labeled::new(Edge::Top, "Haut"),
        Labeled::new(Edge::Bottom, "Bas"),
        Labeled::new(Edge::Left, "Gauche"),
        Labeled::new(Edge::Right, "Droite"),
    ]
}

fn alignment_options() -> Vec<Labeled<IslandAlignment>> {
    vec![
        Labeled::new(IslandAlignment::Start, "Début"),
        Labeled::new(IslandAlignment::Center, "Centre"),
        Labeled::new(IslandAlignment::End, "Fin"),
    ]
}

fn output_options() -> Vec<Labeled<OutputPolicyChoice>> {
    vec![
        Labeled::new(OutputPolicyChoice::Primary, "Principale"),
        Labeled::new(OutputPolicyChoice::All, "Toutes"),
    ]
}

/// Les DEUX variantes du matériau du panneau notifications (lot 3) — une
/// liste fermée alignée sur `PANEL_VARIANTS` (config.rs) : le pick_list ne
/// peut pas produire une valeur que `validate()` refuserait.
fn panel_variant_options() -> Vec<Labeled<String>> {
    vec![
        Labeled::new("a".to_owned(), "Variante A — verre sobre"),
        Labeled::new("b".to_owned(), "Variante B — lentille"),
    ]
}

fn find_labeled<T: Clone + PartialEq>(options: &[Labeled<T>], value: &T) -> Option<Labeled<T>> {
    options.iter().find(|item| &item.value == value).cloned()
}

struct SettingsApp {
    config: IslansiaConfig,
    config_path: PathBuf,
    detection: DetectionReport,
    native: NativeState,
    page: Page,
    editable: bool,
    status: String,
}

#[derive(Debug, Clone, Default)]
struct NativeState {
    loading: bool,
    snapshot: Option<CompositorSnapshot>,
    workspaces: Vec<Workspace>,
    error: Option<String>,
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
                native: NativeState::default(),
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
        FENETRE_INITIALISEE.store(true, Ordering::SeqCst);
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
                } else if let Err(error) = self.config.validate() {
                    self.status = format!("Configuration invalide : {error}");
                } else {
                    match self.config.save_atomic(&self.config_path) {
                        Ok(()) => {
                            // Projection vers le dossier files de l'île (passe 21) :
                            // le service `files` de pleamar est confiné au dossier de
                            // la scène, la scène ne peut donc pas lire ce config.json.
                            // Sans projection (échec d'accès disque), l'île garde ses
                            // défauts déclarés — l'enregistrement lui-même reste bon.
                            self.status =
                                match projection::write_island_projection(&self.config) {
                                    Ok(_) => "Configuration enregistrée, île mise à jour à chaud."
                                        .to_owned(),
                                    Err(error) => format!(
                                        "Configuration enregistrée, projection vers l'île échouée : {error}"
                                    ),
                                };
                        }
                        Err(error) => self.status = format!("Échec d’enregistrement : {error}"),
                    }
                }
            }
            Message::OpenNativeAuthority => {
                let Some(authority) = native_authority(self.detection.compositor) else {
                    self.status =
                        "Aucune autorité de réglages native pour ce compositeur.".to_owned();
                    return Command::none();
                };
                let mut command = ProcessCommand::new(authority.program);
                command.args(authority.args);
                if CARTE_IMPOSEE_ICI.load(Ordering::SeqCst) {
                    command.env_remove(CARTE_DU_COMPOSITEUR);
                }
                self.status = match command.spawn() {
                    Ok(_) => format!(
                        "Paramètres natifs ({}) demandés, sans écriture par Islansia.",
                        authority.program
                    ),
                    Err(_) => format!("Application {} introuvable.", authority.program),
                };
            }
            Message::CloseRequested => {
                FERMETURE_DEMANDEE.store(true, Ordering::SeqCst);
                return window::close();
            }
            Message::ProbeNative => {
                self.native.loading = true;
                self.native.error = None;
                let report = self.detection.clone();
                return Command::perform(
                    future::ready(probe_native(report)),
                    Message::NativeProbed,
                );
            }
            Message::NativeProbed(state) => {
                self.native = state;
            }
            Message::FocusWorkspace(id) => {
                let mut adapter = adapter_factory::from_detection(&self.detection);
                match adapter.focus_workspace(&id) {
                    Ok(()) => self.status = format!("Workspace {id} activé."),
                    Err(error) => self.status = format!("Impossible d’activer {id} : {error}"),
                }
            }
            // Géométrie et placement
            Message::AttachSelected(value) => self.config.island.attach = value,
            Message::EdgeSelected(value) => self.config.island.edge = value,
            Message::AlignmentSelected(value) => self.config.island.alignment = value,
            Message::OutputPolicySelected(value) => self.config.island.outputs = value.to_policy(),
            Message::MarginEdgeChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.margin_edge_pct)
            }
            Message::MarginLateralChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.margin_lateral_pct)
            }
            Message::OffsetXChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.offset_x_pct)
            }
            Message::OffsetYChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.offset_y_pct)
            }
            Message::CompactWidthChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.compact_width_pct)
            }
            Message::MinWidthChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.min_width_pct)
            }
            Message::MaxWidthChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.max_width_pct)
            }
            Message::CompactHeightChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.compact_height_pct)
            }
            Message::ExpandedHeightChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.expanded_height_pct)
            }
            Message::RadiusChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.radius_px)
            }
            Message::BorderChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.border_px)
            }
            Message::PaddingChanged(value) => {
                parse_into(&value, &mut self.config.island.geometry.padding_px)
            }
            Message::ExclusiveZoneChanged(value) => {
                if let Ok(parsed) = value.parse::<u32>() {
                    self.config.island.geometry.exclusive_zone = parsed;
                }
            }
            // Opacité
            Message::OpacityRestingChanged(value) => {
                parse_into(&value, &mut self.config.island.opacity.resting)
            }
            Message::OpacityActiveChanged(value) => {
                parse_into(&value, &mut self.config.island.opacity.active)
            }
            // Animation
            Message::AnimationEnabled(value) => self.config.island.animation.enabled = value,
            Message::DurationScaleChanged(value) => {
                parse_into(&value, &mut self.config.island.animation.duration_scale)
            }
            Message::StaggerMsChanged(value) => {
                if let Ok(parsed) = value.parse::<u32>() {
                    self.config.island.animation.stagger_ms = parsed;
                }
            }
            // Thème
            Message::ThemeActiveChanged(value) => self.config.theme.active = value,
            Message::HighContrast(value) => self.config.theme.high_contrast = value,
            Message::MinimumLuminanceChanged(value) => {
                parse_into(&value, &mut self.config.theme.minimum_luminance)
            }
            Message::MinimumContrastChanged(value) => {
                parse_into(&value, &mut self.config.theme.minimum_contrast)
            }
            // Panneau notifications (lot 3)
            Message::PanelVariantSelected(value) => self.config.panel_variant = value,
            Message::PanelLensPathChanged(value) => self.config.panel_lens_path = value,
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
            nav_button("Thème", Page::Theme, self.page),
        ]
        .spacing(8);
        let content = match self.page {
            Page::General => self.general_view(),
            Page::Privacy => self.privacy_view(),
            Page::Compositor => self.compositor_view(),
            Page::Advanced => self.advanced_view(),
            Page::Theme => self.theme_view(),
        };
        let validation = self.config.validate();
        let save_enabled = self.editable && validation.is_ok();
        let save = if save_enabled {
            button(text("Enregistrer")).on_press(Message::Save)
        } else {
            button(text("Enregistrement bloqué"))
        };
        let error_text = match validation {
            Ok(()) => text(""),
            Err(error) => text(format!("Erreur : {error}")),
        };
        let layout = column![
            text("Islansia").size(32),
            navigation,
            scrollable(content).height(Length::Fill),
            error_text,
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

        let probe_label = if self.native.loading {
            "Sonde en cours..."
        } else {
            "Sonder l’état natif"
        };
        capabilities = capabilities.push(button(text(probe_label)).on_press(Message::ProbeNative));

        if let Some(error) = &self.native.error {
            capabilities = capabilities.push(text(format!("Erreur de sonde : {error}")));
        }

        if !self.native.workspaces.is_empty() {
            capabilities = capabilities.push(text("Workspaces détectés :").size(20));
            let can_focus = self.detection.capabilities.state(Capability::Workspaces)
                == islansia_core::capability::CapabilityState::Available;
            for workspace in &self.native.workspaces {
                let label = format!(
                    "{} {}{}",
                    if workspace.active { "▶" } else { "○" },
                    workspace.name,
                    workspace
                        .output
                        .as_ref()
                        .map(|output| format!(" ({output})"))
                        .unwrap_or_default()
                );
                let button = button(text(label));
                capabilities = capabilities.push(if can_focus {
                    button.on_press(Message::FocusWorkspace(workspace.id.clone()))
                } else {
                    button
                });
            }
        }

        if let Some(snapshot) = &self.native.snapshot {
            if let Some(version) = &snapshot.version {
                capabilities = capabilities.push(text(format!("Version rapportée : {version}")));
            }
            if !snapshot.native_surfaces.is_empty() {
                capabilities = capabilities.push(text("Surfaces natives :").size(20));
                for surface in &snapshot.native_surfaces {
                    capabilities = capabilities.push(text(format!(
                        "{} — visible : {}",
                        surface.id, surface.visible
                    )));
                }
            }
        }

        if let Some(authority) = native_authority(self.detection.compositor) {
            capabilities = capabilities
                .push(button(text(authority.label)).on_press(Message::OpenNativeAuthority));
        }
        capabilities
    }

    fn advanced_view(&self) -> Column<'_, Message> {
        let geometry = &self.config.island.geometry;
        column![
            text("Avancé et secours").size(24),
            text("Les plugins et mods installés restent régis par leurs manifestes et leur activation explicite."),
            text("Aucune mise à jour automatique, restauration système ou écriture de configuration native n’est déclenchée ici."),
            horizontal_rule(1),
            text("Placement").size(20),
            row![text("Mode d’ancrage"), pick_list(
                attach_options(),
                find_labeled(&attach_options(), &self.config.island.attach),
                |choice| Message::AttachSelected(choice.value),
            )]
            .spacing(12),
            row![text("Bord"), pick_list(
                edge_options(),
                find_labeled(&edge_options(), &self.config.island.edge),
                |choice| Message::EdgeSelected(choice.value),
            )]
            .spacing(12),
            row![text("Alignement"), pick_list(
                alignment_options(),
                find_labeled(&alignment_options(), &self.config.island.alignment),
                |choice| Message::AlignmentSelected(choice.value),
            )]
            .spacing(12),
            row![text("Sorties"), pick_list(
                output_options(),
                OutputPolicyChoice::from_policy(&self.config.island.outputs)
                    .and_then(|choice| find_labeled(&output_options(), &choice)),
                |choice| Message::OutputPolicySelected(choice.value),
            )]
            .spacing(12),
            horizontal_rule(1),
            text("Géométrie").size(20),
            numeric_row("Marge bord", geometry.margin_edge_pct, Message::MarginEdgeChanged),
            numeric_row("Marge latérale", geometry.margin_lateral_pct, Message::MarginLateralChanged),
            numeric_row("Décalage X", geometry.offset_x_pct, Message::OffsetXChanged),
            numeric_row("Décalage Y", geometry.offset_y_pct, Message::OffsetYChanged),
            numeric_row("Largeur compacte", geometry.compact_width_pct, Message::CompactWidthChanged),
            numeric_row("Largeur min", geometry.min_width_pct, Message::MinWidthChanged),
            numeric_row("Largeur max", geometry.max_width_pct, Message::MaxWidthChanged),
            numeric_row("Hauteur compacte", geometry.compact_height_pct, Message::CompactHeightChanged),
            numeric_row("Hauteur étendue", geometry.expanded_height_pct, Message::ExpandedHeightChanged),
            numeric_row("Rayon", geometry.radius_px, Message::RadiusChanged),
            numeric_row("Bordure", geometry.border_px, Message::BorderChanged),
            numeric_row("Espacement", geometry.padding_px, Message::PaddingChanged),
            numeric_row_u32("Zone exclusive", geometry.exclusive_zone, Message::ExclusiveZoneChanged),
            horizontal_rule(1),
            text("Opacité").size(20),
            numeric_row("Repos", self.config.island.opacity.resting, Message::OpacityRestingChanged),
            numeric_row("Actif", self.config.island.opacity.active, Message::OpacityActiveChanged),
            horizontal_rule(1),
            text("Animation").size(20),
            checkbox(
                "Activer les animations",
                self.config.island.animation.enabled,
                Message::AnimationEnabled,
            ),
            numeric_row("Échelle de durée", self.config.island.animation.duration_scale, Message::DurationScaleChanged),
            numeric_row_u32("Stagger (ms)", self.config.island.animation.stagger_ms, Message::StaggerMsChanged),
            horizontal_rule(1),
            text("Aperçu").size(20),
            text(preview_text(&self.config)),
            horizontal_rule(1),
            button(text("Réinitialiser uniquement la géométrie"))
                .on_press(Message::ResetGeometry),
        ]
        .spacing(12)
    }

    fn theme_view(&self) -> Column<'_, Message> {
        column![
            text("Thème").size(24),
            text("Choix du thème actif, contrastes et accessibilité."),
            row![
                text("Thème actif"),
                text_input(
                    "nom du thème",
                    &self.config.theme.active,
                    Message::ThemeActiveChanged
                )
                .width(Length::Fill),
            ]
            .spacing(12),
            checkbox(
                "Haut contraste",
                self.config.theme.high_contrast,
                Message::HighContrast,
            ),
            numeric_row(
                "Luminance minimale",
                self.config.theme.minimum_luminance,
                Message::MinimumLuminanceChanged
            ),
            numeric_row(
                "Contraste minimal",
                self.config.theme.minimum_contrast,
                Message::MinimumContrastChanged
            ),
            horizontal_rule(1),
            text("Panneau notifications").size(20),
            text("Matériau du panneau : la variante B plie le verre avec une image de lentille."),
            row![
                text("Matériau"),
                pick_list(
                    panel_variant_options(),
                    find_labeled(&panel_variant_options(), &self.config.panel_variant),
                    |choice| Message::PanelVariantSelected(choice.value),
                )
            ]
            .spacing(12),
            row![
                text("Chemin de lentille"),
                text_input(
                    "chemin d'image (vide = pas de lentille)",
                    &self.config.panel_lens_path,
                    Message::PanelLensPathChanged
                )
                .width(Length::Fill),
            ]
            .spacing(12),
        ]
        .spacing(12)
    }
}

fn numeric_row(
    label: &str,
    value: f64,
    on_change: impl Fn(String) -> Message + 'static,
) -> iced::widget::Row<'static, Message> {
    row![
        text(label).width(Length::Units(160)),
        text_input("0.0", &format_numeric(value), on_change).width(Length::Fill),
    ]
    .spacing(12)
}

fn numeric_row_u32(
    label: &str,
    value: u32,
    on_change: impl Fn(String) -> Message + 'static,
) -> iced::widget::Row<'static, Message> {
    row![
        text(label).width(Length::Units(160)),
        text_input("0", &value.to_string(), on_change).width(Length::Fill),
    ]
    .spacing(12)
}

fn format_numeric(value: f64) -> String {
    if value == value.trunc() {
        format!("{:.1}", value)
    } else {
        format!("{}", value)
    }
}

fn parse_into(value: &str, target: &mut f64) {
    if let Ok(parsed) = value.parse::<f64>() {
        *target = parsed;
    }
}

/// Autorité de réglages native par compositeur (§15.10 : un lien vers
/// l’application native, jamais une réécriture par Islansia). `None` = aucune
/// application graphique native connue : la page n’affiche alors aucun bouton,
/// jamais un réglage fantôme.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NativeAuthority {
    program: &'static str,
    args: &'static [&'static str],
    label: &'static str,
}

fn native_authority(kind: CompositorKind) -> Option<NativeAuthority> {
    match kind {
        CompositorKind::KdePlasma => Some(NativeAuthority {
            program: "systemsettings",
            args: &[],
            label: "Ouvrir System Settings (autorité native KDE)",
        }),
        CompositorKind::Denial => Some(NativeAuthority {
            program: "denial-settings",
            args: &[],
            label: "Ouvrir denial-settings (autorité native denial)",
        }),
        CompositorKind::PleamarWm => Some(NativeAuthority {
            program: "pleamar-wm",
            args: &["control"],
            label: "Ouvrir pleamar-wm control (autorité native pleamar-wm)",
        }),
        CompositorKind::Hyprland | CompositorKind::Unknown => None,
    }
}

/// Assemble l’état natif à partir des résultats de la sonde. Une seule lecture
/// par source : relire `snapshot` après `workspaces` pouvait rapporter un
/// instantané **et** une erreur contradictoires.
fn state_from_results(
    snapshot: Result<CompositorSnapshot, islansia_core::IslansiaError>,
    workspaces: Result<Vec<Workspace>, islansia_core::IslansiaError>,
) -> NativeState {
    let (snapshot, error) = match snapshot {
        Ok(value) => (Some(value), None),
        Err(error) => (None, Some(error.to_string())),
    };
    NativeState {
        loading: false,
        snapshot,
        workspaces: workspaces.unwrap_or_default(),
        error,
    }
}

fn probe_native(report: DetectionReport) -> NativeState {
    let adapter = adapter_factory::from_detection(&report);
    state_from_results(adapter.snapshot(), adapter.workspaces())
}

fn preview_text(config: &IslansiaConfig) -> String {
    let output = OutputInfo {
        name: "Aperçu".to_owned(),
        width: 1920,
        height: 1080,
        scale: 1.0,
        x: 0,
        y: 0,
        primary: true,
        safe_area: SafeArea::default(),
    };
    match compute_placement(
        &output,
        &config.island.geometry,
        config.island.attach,
        config.island.edge,
        config.island.alignment,
        false,
    ) {
        Ok(placement) => format!(
            "{} : position logique ({:.1}, {:.1}) taille {:.1}×{:.1} ; \
             pixels {}×{} ; hauteur étendue {:.1}",
            placement.output,
            placement.logical.x,
            placement.logical.y,
            placement.logical.width,
            placement.logical.height,
            placement.pixels.width,
            placement.pixels.height,
            placement.expanded_height,
        ),
        Err(error) => format!("Aperçu impossible : {error}"),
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
    use super::{choisir_la_carte_du_compositeur, preview_text, Flags, Page, CARTE_DU_COMPOSITEUR};
    use islansia_core::config::IslansiaConfig;
    use islansia_core::geometry::{AttachMode, Edge};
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
            ("theme", Page::Theme),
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
        assert!(analyser(&["----page"]).is_err());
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

    #[test]
    fn validation_refuse_min_width_superieur_compact_width() {
        let mut config = IslansiaConfig::default();
        config.island.geometry.min_width_pct = 0.5;
        config.island.geometry.compact_width_pct = 0.22;
        assert!(config.validate().is_err());
    }

    #[test]
    fn validation_accepte_valeurs_par_defaut() {
        assert!(IslansiaConfig::default().validate().is_ok());
    }

    #[test]
    fn apercu_par_defaut_est_coherent() {
        let config = IslansiaConfig::default();
        let texte = preview_text(&config);
        assert!(texte.contains("Aperçu"));
        assert!(texte.contains("position logique"));
    }

    #[test]
    fn apercu_refuse_geometrie_invalide() {
        let mut config = IslansiaConfig::default();
        config.island.geometry.min_width_pct = 1.0;
        config.island.geometry.compact_width_pct = 0.1;
        let texte = preview_text(&config);
        assert!(texte.contains("Aperçu impossible"));
    }

    #[test]
    fn changement_attach_modifie_l_apercu() {
        let mut config = IslansiaConfig::default();
        config.island.attach = AttachMode::Attached;
        config.island.edge = Edge::Top;
        let attached = preview_text(&config);
        config.island.attach = AttachMode::Detached;
        let detached = preview_text(&config);
        assert_ne!(attached, detached);
    }

    #[test]
    fn autorite_native_par_compositeur() {
        use super::native_authority;
        use islansia_core::capability::CompositorKind;

        let kde = native_authority(CompositorKind::KdePlasma).expect("KDE a une autorité native");
        assert_eq!(kde.program, "systemsettings");
        assert!(kde.args.is_empty());

        let denial =
            native_authority(CompositorKind::Denial).expect("denial a une autorité native");
        assert_eq!(denial.program, "denial-settings");

        let pleamar_wm =
            native_authority(CompositorKind::PleamarWm).expect("pleamar-wm a une autorité native");
        assert_eq!(pleamar_wm.program, "pleamar-wm");
        assert_eq!(pleamar_wm.args, &["control"]);

        // Hyprland et Unknown : aucun bouton natif — jamais de réglage fantôme.
        assert!(native_authority(CompositorKind::Hyprland).is_none());
        assert!(native_authority(CompositorKind::Unknown).is_none());
    }

    #[test]
    fn etat_natif_une_seule_lecture_par_source() {
        use super::state_from_results;
        use islansia_core::adapter::{CompositorSnapshot, Workspace};
        use islansia_core::capability::CompositorKind;
        use islansia_core::IslansiaError;

        let instantane = CompositorSnapshot {
            compositor: CompositorKind::Unknown,
            version: None,
            workspaces: vec![],
            native_surfaces: vec![],
        };
        let echec = IslansiaError::Unsupported {
            compositor: "test",
            capability: "snapshot".to_owned(),
        };

        // Les deux sources répondent : aucun état contradictoire.
        let etat = state_from_results(
            Ok(instantane.clone()),
            Ok(vec![Workspace {
                id: "1".to_owned(),
                name: "1".to_owned(),
                output: None,
                active: true,
            }]),
        );
        assert!(etat.error.is_none());
        assert!(etat.snapshot.is_some());
        assert_eq!(etat.workspaces.len(), 1);

        // L'instantané échoue : pas d'instantané, une erreur — jamais les deux.
        let etat = state_from_results(Err(echec), Ok(vec![]));
        assert!(etat.snapshot.is_none());
        assert!(etat.error.is_some());
        assert!(etat.workspaces.is_empty());

        // Les workspaces échouent : liste vide, l'instantané reste affiché.
        let etat = state_from_results(
            Ok(instantane),
            Err(IslansiaError::InvalidState("sonde absente".to_owned())),
        );
        assert!(etat.snapshot.is_some());
        assert!(etat.error.is_none());
        assert!(etat.workspaces.is_empty());
    }
}
