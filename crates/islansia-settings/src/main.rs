#![forbid(unsafe_code)]

use iced::widget::{column, container, row, scrollable, text, Column};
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
use std::time::Instant;

/// Voie sans interface (« --apply », « --print-path ») : chargée par le banc,
/// elle passe par le même chargement→validation→sauvegarde→projection que le
/// GUI. Aucune ligne du GUI n'en dépend.
mod cli_apply;

/// La palette et les styles « verre » (tokens Vitreus + stylesheets iced 0.7).
mod ui_verre;

/// La pilule vivante du verre : couches composées, aisée et débounce.
mod verre_preview;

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
    // Voie CLI (avant tout le reste) : --apply / --print-path ne lancent pas
    // de fenêtre. cli_apply::run rend None quand les arguments ne sont PAS de
    // la voie CLI — le GUI démarre alors normalement.
    if let Some(code) = cli_apply::run(std::env::args_os().skip(1)) {
        std::process::exit(code);
    }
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
    // Verre, volume, luminosité (refonte Vitreus) : payload en pour cent
    // 0..=100, stocké en fraction /100 — `None` tant que le curseur n'a pas
    // été touché (réglage non géré, l'île garde le sien).
    GlassMixChanged(u16),
    AudioVolumeChanged(u16),
    BrightnessLevelChanged(u16),
    // Le battement du verre : aisée de la pilule, pulsation de la
    // navigation et surveillance de la fenêtre de rétention (débounce).
    // La subscription OUVERTE ne bat que tant que quelque chose doit vivre.
    VerreTick,
    // Application à chaud du verre — LE point de câblage central : la
    // branche update appelle LE noyau partagé de l'agent-chaîne
    // (`crates/islansia-settings/src/apply.rs`, re-exporté par
    // `cli_apply::apply`) : `apply_keys` puis `projection_puis_ecriture`
    // (validate → save_atomic → projection, la même chaîne que la voie CLI
    // `--apply`). Un seul endroit, jamais une seconde copie du chemin.
    ApplyAuto,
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
    /// Le mix de verre AFFICHÉ par la pilule : il tend vers la valeur de la
    /// configuration (la vapeur), jamais un saut sec pendant le drag.
    mix_vivant: verre_preview::TransRect,
    /// La pulsation d'ouverture de page : l'onglet actif se dévoile en
    /// mint (le plus proche d'une fondu d'ouverture que iced 0.7 offre
    /// sans alpha sur les widgets).
    pulsation_nav: verre_preview::TransRect,
    /// La fenêtre de rétention de l'application à chaud (débounce 400 ms),
    /// ré-armée à chaque mouvement de curseur.
    minuteur: verre_preview::MinuteurDebounce,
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
        let mut pulsation_nav = verre_preview::TransRect::nouvelle(0.0);
        pulsation_nav.repars(1.0, Instant::now());
        let mix_initial = config.glass_mix.unwrap_or(0.5);
        (
            Self {
                config,
                config_path,
                detection: DetectionReport::detect(),
                native: NativeState::default(),
                page: page.unwrap_or(Page::General),
                editable,
                status,
                // La pilule démarre sur la valeur gérée (ou au milieu si le
                // réglage n'est pas encore géré) : l'app ouvre SUR l'état
                // du verre, puis la vapeur se stabilise en silence.
                mix_vivant: verre_preview::TransRect::nouvelle(mix_initial),
                pulsation_nav,
                minuteur: verre_preview::MinuteurDebounce::default(),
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
            Message::Navigate(page) => {
                self.page = page;
                // La pastille de la page nouvellement ouverte se dévoile.
                self.pulsation_nav.repars(1.0, Instant::now());
            }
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
                self.enregistrer_et_projeter(
                    "Configuration enregistrée, île mise à jour à chaud.".to_owned(),
                );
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
            // Verre, volume, luminosité : le curseur ne peut produire QUE
            // 0..=100 % — la fraction stockée est donc bornée par
            // construction (0.0..=1.0), sans clamp ni abaissement.
            Message::GlassMixChanged(value) => {
                let fraction = pourcent_vers_fraction(value);
                self.config.glass_mix = Some(fraction);
                // La pilule vit : la vapeur chasse la nouvelle cible, et
                // chaque mouvement retarde la fenêtre d'application.
                self.mix_vivant.nouvelle_cible(fraction, Instant::now());
                self.armer_auto();
            }
            Message::AudioVolumeChanged(value) => {
                self.config.audio_volume = Some(pourcent_vers_fraction(value));
                self.armer_auto();
            }
            Message::BrightnessLevelChanged(value) => {
                self.config.brightness_level = Some(pourcent_vers_fraction(value));
                self.armer_auto();
            }
            Message::VerreTick => {
                // Un pas de vapeur : les valeurs affichées tendent vers
                // leurs cibles ; rien ne saute, rien ne dépasse.
                let maintenant = Instant::now();
                self.mix_vivant.anime(maintenant);
                self.pulsation_nav.anime(maintenant);
                if self.minuteur.expirer(maintenant) {
                    // La fenêtre de rétention a tenu : l'application part
                    // dans un message à part — le point de câblage reste
                    // unique et lisible.
                    return Command::perform(future::ready(()), |_| Message::ApplyAuto);
                }
            }
            Message::ApplyAuto => {
                // ── CÂBLAGE AGENT-CHAÎNE (l'unique point de bascule) ────────
                // L'agent-chaîne a posé `apply.rs` (re-exporté par
                // `cli_apply::apply`) : LE noyau partagé d'application des
                // pivots verriers — le MÊME que la voie CLI `--apply`.
                // Les curseurs ont déjà posé leurs fractions dans la
                // configuration ; ici on les RE-PASSE par le noyau partagé
                // (c'est lui qui garantit l'équivalence GUI/CLI), puis la
                // chaîne commune validate → save_atomic → projection.
                if !self.editable {
                    // Configuration existante invalide : aucune écriture,
                    // jamais — la valeur reste en mémoire, comme partout.
                    return Command::none();
                }
                let mut cles: Vec<(cli_apply::apply::Cle, f64)> = Vec::new();
                if let Some(mix) = self.config.glass_mix {
                    cles.push((cli_apply::apply::Cle::GlassMix, mix));
                }
                if let Some(volume) = self.config.audio_volume {
                    cles.push((cli_apply::apply::Cle::AudioVolume, volume));
                }
                if let Some(luminosite) = self.config.brightness_level {
                    cles.push((cli_apply::apply::Cle::BrightnessLevel, luminosite));
                }
                if cles.is_empty() {
                    // Aucun réglage verrier touché : rien à appliquer.
                    return Command::none();
                }
                let resultat = match cli_apply::apply::apply_keys(&mut self.config, &cles) {
                    Ok(()) => {
                        cli_apply::apply::projection_puis_ecriture(&self.config, &self.config_path)
                    }
                    Err(erreur) => Err(erreur),
                };
                self.status = match resultat {
                    Ok(()) => "Verre appliqué à chaud : configuration enregistrée, île \
                               mise à jour."
                        .to_owned(),
                    Err(erreur) => format!("Application à chaud échouée : {erreur}"),
                };
            }
        }
        Command::none()
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        let evenements = subscription::events_with(|event, _| match event {
            Event::Window(window::Event::CloseRequested) => Some(Message::CloseRequested),
            _ => None,
        });
        // La vapeur ne bat que tant que quelque chose doit vivre : une
        // aisée en cours, une pulsation ouverte ou une fenêtre de rétention
        // armée. Au repos, PLUS AUCUN tick — l'app dort, silencieuse.
        if !verre_preview::occupe(&self.mix_vivant, &self.pulsation_nav, &self.minuteur) {
            return evenements;
        }
        subscription::Subscription::batch(vec![
            evenements,
            iced::time::every(verre_preview::PAS_TICK).map(|_| Message::VerreTick),
        ])
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let navigation = row![
            nav_button(
                "Général",
                Page::General,
                self.page,
                self.pulsation_nav.affiche
            ),
            nav_button(
                "Confidentialité",
                Page::Privacy,
                self.page,
                self.pulsation_nav.affiche
            ),
            nav_button(
                "Compositeur",
                Page::Compositor,
                self.page,
                self.pulsation_nav.affiche
            ),
            nav_button(
                "Avancé",
                Page::Advanced,
                self.page,
                self.pulsation_nav.affiche
            ),
            nav_button("Thème", Page::Theme, self.page, self.pulsation_nav.affiche),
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
            ui_verre::bouton_verre(text("Enregistrer"), Some(Message::Save))
        } else {
            ui_verre::bouton_verre(text("Enregistrement bloqué"), None)
        };
        let error_text = match &validation {
            Ok(()) => text(""),
            Err(error) => ui_verre::alerte(format!("Erreur : {error}")),
        };
        // L'en-tête porte la signature du verre : le titre en une seule
        // masse (police par défaut — Space Grotesk n'est PAS embarquée et
        // ne doit JAMAIS devenir une dépendance de rendu) et le filet
        // d'accent mint, la remaque visuelle de Vitreus.
        let entête = column![
            text("Islansia").size(32),
            navigation,
            ui_verre::filet_accent::<Message>(2),
        ]
        .spacing(12);
        let layout = column![
            entête,
            scrollable(content)
                .height(Length::Fill)
                .style(iced::theme::Scrollable::Custom(Box::new(
                    ui_verre::DefilementVerre,
                ))),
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
    /// (Re)arme la fenêtre de rétention de l'application à chaud : une
    /// configuration existante invalide n'écrit RIEN, jamais — le débounce
    /// ne s'arme même pas.
    fn armer_auto(&mut self) {
        if self.editable {
            self.minuteur
                .armee(Instant::now(), verre_preview::FENETRE_APPLY);
        }
    }

    /// Enregistre la configuration PUIS la projette vers l'île — LE chemin
    /// partagé du bouton Enregistrer ET de l'application à chaud du verre
    /// (débounce) : une seule source de vérité pour valider, écrire et
    /// projeter ; seul le libellé de succès change. La séquence est
    /// exactement celle de `Message::Save` depuis la passe 21.
    fn enregistrer_et_projeter(&mut self, libelle_succes: String) {
        if !self.editable {
            self.status =
                "Enregistrement refusé : la configuration existante est invalide.".to_owned();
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
                    self.status = match projection::write_island_projection(&self.config) {
                        Ok(_) => libelle_succes,
                        Err(error) => format!(
                            "Configuration enregistrée, projection vers l'île échouée : {error}"
                        ),
                    };
                }
                Err(error) => self.status = format!("Échec d’enregistrement : {error}"),
            }
        }
    }

    fn general_view(&self) -> Column<'_, Message> {
        let bands = row![ui_verre::legende("Bandes du spectre")].spacing(8);
        let bands = [4, 8, 16].into_iter().fold(bands, |row, count| {
            row.push(ui_verre::bouton_verre(
                text(count.to_string()).width(Length::Units(32)),
                Some(Message::SpectrumBands(count)),
            ))
        });
        column![ui_verre::carte(
            column![
                ui_verre::titre("Île et dock").size(24),
                ui_verre::case_verre(
                    "Activer l’île",
                    self.config.island.enabled,
                    Message::IslandEnabled,
                ),
                ui_verre::case_verre(
                    "Réduire les animations",
                    self.config.island.animation.reduced_motion,
                    Message::ReducedMotion,
                ),
                ui_verre::case_verre(
                    "Respecter la safe-area",
                    self.config.island.geometry.safe_area,
                    Message::SafeArea,
                ),
                ui_verre::case_verre(
                    "Activer le spectre",
                    self.config.island.spectrum.enabled,
                    Message::SpectrumEnabled,
                ),
                Element::from(bands),
                ui_verre::case_verre(
                    "Activer le dock",
                    self.config.dock.enabled,
                    Message::DockEnabled,
                ),
                ui_verre::case_verre(
                    "Activer les données média",
                    self.config.media.enabled,
                    Message::MediaEnabled,
                ),
                ui_verre::case_verre(
                    "Activer les paroles",
                    self.config.media.lyrics_enabled,
                    Message::LyricsEnabled,
                ),
            ]
            .spacing(12)
            .into()
        )]
        .spacing(12)
    }

    fn privacy_view(&self) -> Column<'_, Message> {
        column![ui_verre::carte(
            column![
                ui_verre::titre("Confidentialité").size(24),
                ui_verre::case_verre(
                    "Historique du presse-papiers (désactivé par défaut)",
                    self.config.privacy.clipboard_history,
                    Message::ClipboardHistory,
                ),
                ui_verre::case_verre(
                    "Purger le presse-papiers au verrouillage",
                    self.config.privacy.clear_clipboard_on_lock,
                    Message::ClearClipboardOnLock,
                ),
                ui_verre::case_verre(
                    "Masquer les médias au verrouillage",
                    self.config.privacy.mask_media_on_lock,
                    Message::MaskMediaOnLock,
                ),
                ui_verre::case_verre(
                    "Masquer les paroles au verrouillage",
                    self.config.privacy.mask_lyrics_on_lock,
                    Message::MaskLyricsOnLock,
                ),
                ui_verre::case_verre(
                    "Masquer les notifications au verrouillage",
                    self.config.privacy.mask_notifications_on_lock,
                    Message::MaskNotificationsOnLock,
                ),
            ]
            .spacing(12)
            .into()
        )]
        .spacing(12)
    }

    fn compositor_view(&self) -> Column<'_, Message> {
        let mut capabilities = column![
            ui_verre::titre("Compositeur et capacités").size(24),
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
        capabilities = capabilities.push(ui_verre::bouton_verre(
            text(probe_label),
            Some(Message::ProbeNative),
        ));

        if let Some(error) = &self.native.error {
            capabilities =
                capabilities.push(ui_verre::alerte(format!("Erreur de sonde : {error}")));
        }

        if !self.native.workspaces.is_empty() {
            capabilities = capabilities.push(ui_verre::titre("Workspaces détectés :").size(20));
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
                capabilities = capabilities.push(if can_focus {
                    ui_verre::bouton_verre(
                        text(label),
                        Some(Message::FocusWorkspace(workspace.id.clone())),
                    )
                } else {
                    ui_verre::bouton_verre(text(label), None)
                });
            }
        }

        if let Some(snapshot) = &self.native.snapshot {
            if let Some(version) = &snapshot.version {
                capabilities = capabilities.push(text(format!("Version rapportée : {version}")));
            }
            if !snapshot.native_surfaces.is_empty() {
                capabilities = capabilities.push(ui_verre::titre("Surfaces natives :").size(20));
                for surface in &snapshot.native_surfaces {
                    capabilities = capabilities.push(text(format!(
                        "{} — visible : {}",
                        surface.id, surface.visible
                    )));
                }
            }
        }

        if let Some(authority) = native_authority(self.detection.compositor) {
            capabilities = capabilities.push(ui_verre::bouton_verre(
                text(authority.label),
                Some(Message::OpenNativeAuthority),
            ));
        }
        column![ui_verre::carte(capabilities.into())].spacing(12)
    }

    fn advanced_view(&self) -> Column<'_, Message> {
        let geometry = &self.config.island.geometry;
        column![
            ui_verre::carte(
                column![
                    ui_verre::titre("Placement").size(20),
                    row![text("Mode d’ancrage"), ui_verre::liste_verre(
                        attach_options(),
                        find_labeled(&attach_options(), &self.config.island.attach),
                        |choice| Message::AttachSelected(choice.value),
                    )]
                    .spacing(12),
                    row![text("Bord"), ui_verre::liste_verre(
                        edge_options(),
                        find_labeled(&edge_options(), &self.config.island.edge),
                        |choice| Message::EdgeSelected(choice.value),
                    )]
                    .spacing(12),
                    row![text("Alignement"), ui_verre::liste_verre(
                        alignment_options(),
                        find_labeled(&alignment_options(), &self.config.island.alignment),
                        |choice| Message::AlignmentSelected(choice.value),
                    )]
                    .spacing(12),
                    row![text("Sorties"), ui_verre::liste_verre(
                        output_options(),
                        OutputPolicyChoice::from_policy(&self.config.island.outputs)
                            .and_then(|choice| find_labeled(&output_options(), &choice)),
                        |choice| Message::OutputPolicySelected(choice.value),
                    )]
                    .spacing(12),
                ]
                .spacing(12)
                .into()
            ),
            ui_verre::carte(
                column![
                    ui_verre::titre("Géométrie").size(20),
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
                ]
                .spacing(12)
                .into()
            ),
            ui_verre::carte(
                column![
                    ui_verre::titre("Opacité").size(20),
                    numeric_row("Repos", self.config.island.opacity.resting, Message::OpacityRestingChanged),
                    numeric_row("Actif", self.config.island.opacity.active, Message::OpacityActiveChanged),
                    ui_verre::filet::<Message>(1),
                    ui_verre::titre("Animation").size(20),
                    ui_verre::case_verre(
                        "Activer les animations",
                        self.config.island.animation.enabled,
                        Message::AnimationEnabled,
                    ),
                    numeric_row("Échelle de durée", self.config.island.animation.duration_scale, Message::DurationScaleChanged),
                    numeric_row_u32("Stagger (ms)", self.config.island.animation.stagger_ms, Message::StaggerMsChanged),
                ]
                .spacing(12)
                .into()
            ),
            ui_verre::carte(
                column![
                    ui_verre::titre("Avancé et secours").size(24),
                    ui_verre::legende(
                        "Les plugins et mods installés restent régis par leurs manifestes et leur activation explicite.",
                    ),
                    ui_verre::legende(
                        "Aucune mise à jour automatique, restauration système ou écriture de configuration native n’est déclenchée ici.",
                    ),
                    ui_verre::filet::<Message>(1),
                    ui_verre::titre("Aperçu").size(20),
                    text(preview_text(&self.config)),
                    ui_verre::bouton_verre(
                        text("Réinitialiser uniquement la géométrie"),
                        Some(Message::ResetGeometry),
                    ),
                ]
                .spacing(12)
                .into()
            ),
        ]
        .spacing(12)
    }

    fn theme_view(&self) -> Column<'_, Message> {
        column![
            self.carte_verre(),
            ui_verre::carte(
                column![
                    ui_verre::titre("Thème").size(24),
                    text("Choix du thème actif, contrastes et accessibilité."),
                    row![
                        text("Thème actif"),
                        ui_verre::saisie_verre(
                            "nom du thème",
                            &self.config.theme.active,
                            Length::Fill,
                            Message::ThemeActiveChanged,
                        ),
                    ]
                    .spacing(12),
                    ui_verre::case_verre(
                        "Haut contraste",
                        self.config.theme.high_contrast,
                        Message::HighContrast,
                    ),
                    numeric_row(
                        "Luminance minimale",
                        self.config.theme.minimum_luminance,
                        Message::MinimumLuminanceChanged,
                    ),
                    numeric_row(
                        "Contraste minimal",
                        self.config.theme.minimum_contrast,
                        Message::MinimumContrastChanged,
                    ),
                ]
                .spacing(12)
                .into()
            ),
            ui_verre::carte(
                column![
                    ui_verre::titre("Panneau notifications").size(20),
                    text(
                        "Matériau du panneau : la variante B plie le verre avec une image de lentille."
                    ),
                    row![
                        text("Matériau"),
                        ui_verre::liste_verre(
                            panel_variant_options(),
                            find_labeled(&panel_variant_options(), &self.config.panel_variant),
                            |choice| Message::PanelVariantSelected(choice.value),
                        )
                    ]
                    .spacing(12),
                    row![
                        text("Chemin de lentille"),
                        ui_verre::saisie_verre(
                            "chemin d'image (vide = pas de lentille)",
                            &self.config.panel_lens_path,
                            Length::Fill,
                            Message::PanelLensPathChanged,
                        ),
                    ]
                    .spacing(12),
                ]
                .spacing(12)
                .into()
            ),
        ]
        .spacing(12)
    }

    /// La CARTE DU VERRE — placée EN TÊTE de la page Thème : l'aperçu
    /// vivant d'abord, puis les trois curseurs qui font vivre l'app.
    fn carte_verre(&self) -> Element<'_, Message> {
        let mix_affiche = self.mix_vivant.affiche;
        let aperçu = column![
            ui_verre::pilule::<Message>(mix_affiche),
            row![
                ui_verre::legende("Liquide").width(Length::Fill),
                ui_verre::accent(format!("{:.0} %", (mix_affiche * 100.0).round()))
                    .width(Length::Fill)
                    .horizontal_alignment(iced::alignment::Horizontal::Center),
                ui_verre::legende("Dépoli")
                    .width(Length::Fill)
                    .horizontal_alignment(iced::alignment::Horizontal::Right),
            ]
            .spacing(8),
        ]
        .spacing(6);
        ui_verre::carte(
            column![
                ui_verre::titre("Verre").size(20),
                Element::from(aperçu),
                slider_row(
                    "Mix du verre (%)",
                    self.config.glass_mix,
                    Message::GlassMixChanged,
                ),
                slider_row(
                    "Volume (%)",
                    self.config.audio_volume,
                    Message::AudioVolumeChanged,
                ),
                slider_row(
                    "Luminosité (%)",
                    self.config.brightness_level,
                    Message::BrightnessLevelChanged,
                ),
                ui_verre::legende(
                    "Réglages optionnels (0..100 %) : tant que le curseur n'a pas été touché, la valeur n'est pas gérée et l'île garde la sienne. Enregistrer projette la valeur vers l'île à chaud.",
                ),
            ]
            .spacing(12)
            .into(),
        )
        .into()
    }
}

fn numeric_row(
    label: &str,
    value: f64,
    on_change: impl Fn(String) -> Message + 'static,
) -> iced::widget::Row<'static, Message> {
    row![
        text(label).width(Length::Units(160)),
        ui_verre::saisie_verre("0.0", &format_numeric(value), Length::Fill, on_change),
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
        ui_verre::saisie_verre("0", &value.to_string(), Length::Fill, on_change),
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

/// Ligne de curseur du verre (refonte Vitreus) — même gabarit que
/// [`numeric_row`] : libellé à largeur fixe, contrôle remplissant la ligne.
/// Le payload est le POUR CENT 0..=100 (unité utilisateur), converti en
/// fraction à la réception ([`pourcent_vers_fraction`]). Chaque moulinet
/// ré-arme lui-même la fenêtre d'application à chaud (lever de sourcis :
/// le débounce VIT dans la branche des messages, pas ici).
fn slider_row(
    label: &str,
    value: Option<f64>,
    on_change: impl Fn(u16) -> Message + 'static,
) -> iced::widget::Row<'static, Message> {
    row![
        ui_verre::legende(label).width(Length::Units(160)),
        ui_verre::curseur_verre(0..=100, pourcent_affiche(value), on_change),
    ]
    .spacing(12)
}

/// Pour cent affiché par le curseur du verre : la fraction de la
/// configuration (0..1) ramène à 0..=100, arrondie au point le plus proche.
/// `None` = réglage non géré : le curseur se pose au milieu (50) et NE
/// écrit une valeur QUE si l'utilisateur le déplace.
fn pourcent_affiche(value: Option<f64>) -> u16 {
    value
        .map(|fraction| (fraction * 100.0).round() as u16)
        .unwrap_or(50)
}

/// Écriture du curseur : pour cent → fraction, exactement /100 (0..=100 →
/// 0.0..=1.0, borné par construction — aucune valeur hors bornes ne peut
/// sortir d'un curseur 0..=100).
fn pourcent_vers_fraction(pourcent: u16) -> f64 {
    f64::from(pourcent) / 100.0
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

/// L'onglet de navigation : la page courante est une pastille mint qui se
/// dévoile (pulsation portée par [`verre_preview::TransRect`]), les autres
/// ouvrent leur page, texte secondaire jusqu'au survol.
fn nav_button(
    label: &str,
    page: Page,
    current: Page,
    intensite: f64,
) -> iced::widget::Button<'_, Message> {
    let actif = page == current;
    ui_verre::bouton_nav(
        label,
        actif,
        intensite,
        (!actif).then_some(Message::Navigate(page)),
    )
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
    use super::{
        choisir_la_carte_du_compositeur, pourcent_affiche, pourcent_vers_fraction, preview_text,
        Flags, Message, NativeState, Page, SettingsApp, CARTE_DU_COMPOSITEUR,
    };
    use crate::verre_preview;
    use iced::Application as _;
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

    // — Verre, volume, luminosité (refonte Vitreus) : conversions pour cent
    // ↔ fraction du curseur, aucune perte au aller-retour.
    #[test]
    fn curseurs_verre_conversions_exactes() {
        assert_eq!(pourcent_vers_fraction(0), 0.0);
        assert_eq!(pourcent_vers_fraction(100), 1.0);
        assert_eq!(pourcent_vers_fraction(37), 0.37);
        assert_eq!(pourcent_affiche(Some(0.37)), 37);
        assert_eq!(pourcent_affiche(Some(0.0)), 0);
        assert_eq!(pourcent_affiche(Some(1.0)), 100);
        // Non géré : curseur au milieu, AUCUNE écriture produite tant que
        // l'utilisateur ne déplace pas le curseur.
        assert_eq!(pourcent_affiche(None), 50);
        // Aller-retour exact sur tous les crans utiles du curseur.
        for pourcent in [0u16, 1, 25, 50, 75, 99, 100] {
            assert_eq!(
                pourcent_affiche(Some(pourcent_vers_fraction(pourcent))),
                pourcent,
                "{pourcent} %"
            );
        }
    }

    #[test]
    fn config_verre_chargee_et_projetee_bout_en_bout() {
        use islansia_core::projection;
        let config = IslansiaConfig {
            glass_mix: Some(0.37),
            audio_volume: Some(1.0),
            ..IslansiaConfig::default()
        };
        // Réglage touché seul : la projection porte les deux, pas le troisième.
        let projecee = projection::island_projection(&config);
        assert_eq!(projecee["glass_mix"], 0.37);
        assert_eq!(projecee["audio_volume"], 1.0);
        assert!(projecee.get("brightness_level").is_none());
        config.validate().unwrap();
    }

    // — Application à chaud du verre : UN débounce partagé, armé par les
    // trois curseurs, ré-armé à chaque mouvement, exécuté par VerreTick au
    // terme de la fenêtre. Aucun test n'écrit sur disque : l'arme, la
    // vapeur et la garde hors-écriture sont les seuls états vérifiés ici.
    fn app_de_test() -> SettingsApp {
        SettingsApp {
            config: IslansiaConfig::default(),
            config_path: PathBuf::from("/tmp/islansia-settings-essai-inexistant.json"),
            detection: islansia_core::detection::DetectionReport::detect(),
            native: NativeState::default(),
            page: Page::Theme,
            editable: true,
            status: String::new(),
            mix_vivant: verre_preview::TransRect::nouvelle(0.5),
            pulsation_nav: verre_preview::TransRect::nouvelle(1.0),
            minuteur: verre_preview::MinuteurDebounce::default(),
        }
    }

    #[test]
    fn edition_de_curseur_arment_le_meme_debounce_partage() {
        use std::time::Duration;
        let mut app = app_de_test();
        app.update(Message::GlassMixChanged(37));
        assert_eq!(app.config.glass_mix, Some(0.37));
        assert!(app.minuteur.est_arme(), "changement de mix : débounce armé");
        assert!(
            !app.mix_vivant.est_etablie(),
            "la pilule vit derrière le curseur"
        );
        // La fenêtre vient d'être armée : rien n'a filé.
        assert!(!app.minuteur.expirer(std::time::Instant::now()));
        // Volume : la MÊME arme, la fenêtre glisse.
        app.update(Message::AudioVolumeChanged(10));
        assert_eq!(app.config.audio_volume, Some(0.1));
        assert!(app.minuteur.est_arme());
        // Réelle attente de la fenêtre (400 ms) puis un tick de verre : la
        // vapeur a avancé et l'arme se consomme EXACTEMENT une fois.
        std::thread::sleep(verre_preview::FENETRE_APPLY + Duration::from_millis(15));
        app.update(Message::VerreTick);
        assert!(!app.minuteur.est_arme(), "l'arme filée est consommée");
        app.update(Message::VerreTick);
        assert!(!app.minuteur.est_arme(), "jamais deux fois");
    }

    #[test]
    fn hors_ecriture_le_debounce_ne_s_arme_pas_et_l_application_ne_part_pas() {
        let mut app = app_de_test();
        app.editable = false;
        app.update(Message::GlassMixChanged(37));
        assert!(
            !app.minuteur.est_arme(),
            "configuration invalide : rien ne s'arme"
        );
        // La branche d'application reste un no-op sûr (aucun fichier touché).
        app.update(Message::ApplyAuto);
        assert_eq!(app.config.glass_mix, Some(0.37), "valeur gardée en mémoire");
    }

    #[test]
    fn navigation_pousse_la_pulsation_de_la_pastille() {
        let mut app = app_de_test();
        app.pulsation_nav = verre_preview::TransRect::nouvelle(1.0);
        app.update(Message::Navigate(Page::Privacy));
        assert_eq!(app.page, Page::Privacy);
        assert_eq!(app.pulsation_nav.affiche, 0.0, "l'onglet repart de zéro");
        assert_eq!(app.pulsation_nav.cible, 1.0, "pour se dévoiler");
    }

    #[test]
    fn application_auto_sans_reglage_touche_n_ecrit_rien() {
        let mut app = app_de_test();
        app.update(Message::ApplyAuto);
        assert!(
            !std::path::Path::new(&app.config_path).exists(),
            "aucune écriture sans réglage verrier touché"
        );
        // Le statut reste sain, aucun échec fabriqué.
        assert_eq!(app.status, "");
    }
}
