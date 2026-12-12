// settia — app Paramètres d'Islansia (spec §10 : Rust/iced, fenêtre standard, pas une layer).
// Réglages persistés dans ~/.config/islansia/settings.json (source unique) : l'île les
// applique au démarrage et les suit en direct via son watcher (island.luau).
// Forme et collé configurables PAR MODE : base (compact) et développé (étendu).
use iced::widget::{button, checkbox, column, container, row, slider, text};
use iced::{Background, Color, Element};
use std::path::{Path, PathBuf};

// Formes de la bulle supportées par l'île (primitives pleamar : box/ellipse/path Bézier).
const SHAPES: [&str; 7] = ["pill", "carré", "cercle", "ovale", "losange", "trapèze", "trapèze inv."];

fn main() -> iced::Result {
    iced::application(Settia::default, Settia::update, Settia::view)
        .title("settia")
        // Clear du window transparent : sans ça, iced efface le framebuffer avec le fond
        // du thème (opaque ≈(43,45,49)) et le voile alpha 0,5 du container compose sur
        // une base opaque → fenêtre 100 % opaque (mesuré (36,37,40) = bug constaté).
        .style(|state: &Settia, _: &iced::Theme| iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: fg_color(state.scheme),
        })
        .window(iced::window::Settings {
            size: iced::Size::new(560.0, 660.0),   // +120 : section Wallpaper (skwd-wall) ; +70 : le slider lissage poussait Appliquer hors écran à 470
            transparent: true,   // fusion glass : le fond de la fenêtre est le voile
            blur: true,          // demande le blur compositeur derrière (winit → org_kde_kwin_blur — IGNORÉ ici : KWin n'annonce pas l'ancien protocole ; le blur vient du force-blur DX par classe)
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: "islansia-settia".to_string(),   // classe Wayland stable — better-blur-dx force le blur dessus (WindowClasses)
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}

fn fg_color(scheme: i32) -> Color {
    // scheme: 1 = sombre, 2 = clair, 0 = sans préférence (repli sombre), comme l'île.
    if scheme == 2 {
        Color { r: 0.114, g: 0.114, b: 0.122, a: 1.0 }   // #1d1d1f
    } else {
        Color { r: 0.961, g: 0.969, b: 0.961, a: 1.0 }   // #f5f7f5
    }
}

// Le voile de settia = le même voile que l'île : alpha 0,5 CONSTANT + couleur mixée à
// t = 0,2 CONSTANT (règle actée : voile 20 % h24, jamais lié au slider — voir
// PROJECT_CONTEXT « FIX APPLIQUÉ »). blur_mix ne touche pas ce style ; il pilote
// BlurStrength DX en direct (canal write_blur_strength, clamp 1..15).
fn glass_style(scheme: i32, blur_mix: f32) -> container::Style {
    let _ = blur_mix;   // inerte ici depuis le fix 20 % constant (documenté)
    let t = 0.2;
    let mixc = |a: f32, b: f32| a + (b - a) * t;
    let bg = if scheme == 2 {
        // clair : gris clair → smoke assombri (même recette que l'île, milk)
        Color { r: mixc(0.925, 0.55), g: mixc(0.933, 0.56), b: mixc(0.953, 0.58), a: 0.5 }
    } else {
        // sombre : #1d1d1f → smoke ≈(10,10,12)
        Color { r: mixc(0.114, 0.039), g: mixc(0.114, 0.039), b: mixc(0.122, 0.047), a: 0.5 }
    };
    container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(fg_color(scheme)),
        // coins arrondis du verre (même famille que l'île) : la fenêtre est transparente,
        // les coins hors container laissent voir le bureau — look bulle liquid glass.
        border: iced::Border { radius: 14.0.into(), ..Default::default() },
        ..Default::default()
    }
}

fn config_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(format!("{home}/.config/islansia/settings.json"))
}

fn pleamar_path() -> String {
    std::env::var("ISLANSIA_PLEAMAR").unwrap_or_else(|_| {
        let home = std::env::var("HOME").unwrap_or_default();
        format!("{home}/Téléchargements/Islansia-amont/pleamar/target/release/pleamar")
    })
}

// Extrait un nombre d'un JSON simple {"cle":N} — minimal, pas de dépendance.
// shortcut: seules les clés au premier niveau ; passer à serde_json si la config se complexifie.
fn json_get_f32(text: &str, key: &str) -> Option<f32> {
    let pat = format!("\"{key}\"");
    let idx = text.find(&pat)? + pat.len();
    let rest = text[idx..].trim_start_matches(|c: char| c == ' ' || c == ':' || c == '\t');
    let num: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    if num.is_empty() { None } else { num.parse().ok() }
}

fn json_get_bool(text: &str, key: &str) -> Option<bool> {
    let pat = format!("\"{key}\"");
    let idx = text.find(&pat)? + pat.len();
    let rest = text[idx..].trim_start_matches(|c: char| c == ' ' || c == ':' || c == '\t');
    if rest.starts_with("true") { Some(true) }
    else if rest.starts_with("false") { Some(false) }
    else { None }
}

// Écriture tout ou rien : d'abord à côté, puis en place (recette files.write de pleamar).
fn write_settings(path: &Path, s: &Settia) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let content = format!(
        "{{\"blur_mix\":{},\"halo\":{},\"shape_rest\":{},\"shape_dev\":{},\"attached_rest\":{},\"attached_dev\":{},\"smooth\":{},\"notif_backend\":{}}}\n",
        s.blur_mix.round() as i64,
        s.halo.round() as i64,
        s.shape_rest,
        s.shape_dev,
        s.attached_rest,
        s.attached_dev,
        s.smooth.round() as i64,
        s.notif_backend
    );
    std::fs::write(&tmp, content)?;
    std::fs::rename(tmp, path)
}

// Probe d'un fact de l'île (repli quand le store est absent — color.scheme ne se
// persist pas, c'est une lecture système).
fn read_fact(name: &str, fallback: f32) -> f32 {
    let out = std::process::Command::new(pleamar_path())
        .arg("--say").arg("island")
        .arg(format!("get {name}"))
        .output();
    match out {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout);
            let last = text.lines().last().unwrap_or("");
            last.trim().parse().unwrap_or(fallback)
        }
        Err(_) => fallback,
    }
}

fn scheme_value() -> i32 {
    read_fact("color.scheme", 0.0) as i32
}

fn scheme_label(scheme: i32) -> String {
    match scheme {
        1 => "Thème système : sombre".to_string(),
        2 => "Thème système : clair".to_string(),
        _ => "Thème système : sans préférence".to_string(),
    }
}

// skwd-wall (https://github.com/liixini/skwd-wall) = moteur + sélecteur de wallpaper,
// couche wallpaper du futur shell plein écran. Le sélecteur `skwd-wall-v2` se lance et
// se ferme seul ; le démon `skwd-walld.service` garde le wallpaper appliqué.
// Sur KDE Plasma le plugin skwd-paper-plasma est requis (Plasma contrôle la couche background).
fn skwd_installed() -> bool {
    std::process::Command::new("which")
        .arg("skwd-wall-v2")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn walld_active() -> bool {
    std::process::Command::new("systemctl")
        .args(["--user", "is-active", "skwd-walld"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "active")
        .unwrap_or(false)
}

fn walld_set(active: bool) {
    let verb = if active { "start" } else { "stop" };
    let _ = std::process::Command::new("systemctl")
        .args(["--user", verb, "skwd-walld"])
        .output();
}

struct Settia {
    blur_mix: f32,
    halo: f32,
    shape_rest: usize,
    shape_dev: usize,
    attached_rest: bool,
    attached_dev: bool,
    smooth: f32,
    notif_backend: bool,   // true = l'île est le centre notifs (pleamar privé) ; false = le démon système (KDE/GNOME…) les garde
    scheme: i32,
    status: String,
    // throttle du canal compositor (kwriteconfig6 + reconfigureEffect) pendant le drag
    last_blur_write: Option<std::time::Instant>,
    skwd_present: bool,   // binaire skwd-wall-v2 trouvé dans le PATH
    walld_on: bool,       // démon skwd-walld actif (session)
}

// blur_mix → BlurStrength DX (le « Fusion glass » du slider).
// blur_mix 0..100 → force DX 1..15, TOUJOURS écrite : depuis le 12/12 l'île demande le blur
// en permanence (glass ≥ 60, « d'abord le blur puis le voile 20 % ») — il n'y a plus d'état
// « net pur » côté île, donc 0 = blur le plus doux (1), pas « pas d'écriture ».
// Le kcfg de DX n'a pas de min/max et blurStrengthValues n'a que 15 entrées (blur.cpp) —
// toute valeur hors 1..15 SEGFAULT KWin (crash 06/12 vérifié par la source + coredump).
// Clamp dur ici, défense partout.
fn blur_strength(blur_mix: f32) -> Option<i32> {
    let s = (1.0 + blur_mix / 100.0 * 14.0).round() as i32;
    Some(s.clamp(1, 15))
}

// Écrit la force du blur DX dans kwinrc puis relance le reconfigure de l'effet (live).
// kwriteconfig6 bloquant (~50 ms) D'ABORD, gdbus en fire-and-forget ensuite — sinon
// reconfigureEffect relit l'ancienne valeur (race).
fn write_blur_strength(strength: i32) {
    let s = strength.clamp(1, 15).to_string();
    let _ = std::process::Command::new("kwriteconfig6")
        .args(["--file", "kwinrc", "--group", "Effect-better-blur-dx", "--key", "BlurStrength", "--type", "int", &s])
        .output();
    let _ = std::process::Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.kde.KWin", "--object-path", "/Effects",
               "--method", "org.kde.kwin.Effects.reconfigureEffect", "better_blur_dx"])
        .spawn();
}

impl Default for Settia {
    fn default() -> Self {
        let file = std::fs::read_to_string(config_path()).ok();
        let store = file.as_deref();
        let scheme = scheme_value();
        let mut status = scheme_label(scheme);
        if std::process::Command::new("pgrep").arg("-x").arg("pleamar").output()
            .map(|o| !o.status.success()).unwrap_or(true)
        {
            status.push_str(" — île non lancée (launch.sh)");
        }
        // Compat : anciennes clés "shape"/"attached" = le mode de base.
        let old_shape = store.and_then(|t| json_get_f32(t, "shape"));
        let old_att = store.and_then(|t| json_get_bool(t, "attached"));
        let pick = |v: Option<f32>, old: Option<f32>, def: usize| -> usize {
            v.or(old).map(|x| (x as usize).min(SHAPES.len() - 1)).unwrap_or(def)
        };
        Self {
            blur_mix: store
                .and_then(|t| json_get_f32(t, "blur_mix"))
                .unwrap_or_else(|| read_fact("blur_mix", 0.0)),
            halo: store
                .and_then(|t| json_get_f32(t, "halo"))
                .unwrap_or_else(|| read_fact("halo", 40.0)),
            shape_rest: pick(store.and_then(|t| json_get_f32(t, "shape_rest")), old_shape, 0),
            shape_dev: pick(store.and_then(|t| json_get_f32(t, "shape_dev")), None, 6),
            attached_rest: store
                .and_then(|t| json_get_bool(t, "attached_rest"))
                .or(old_att)
                .unwrap_or(false),
            attached_dev: store
                .and_then(|t| json_get_bool(t, "attached_dev"))
                .unwrap_or(false),
            smooth: store
                .and_then(|t| json_get_f32(t, "smooth"))
                .unwrap_or(40.0),
            notif_backend: store
                .and_then(|t| json_get_bool(t, "notif_backend"))
                .unwrap_or(false),
            scheme,
            status,
            last_blur_write: None,
            skwd_present: skwd_installed(),
            walld_on: walld_active(),
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    BlurMix(f32),
    Halo(f32),
    ShapeRest(usize),
    ShapeDev(usize),
    AttachedRest(bool),
    AttachedDev(bool),
    Smooth(f32),
    NotifBackend(bool),
    LaunchSkwd,
    ToggleWalld,
    Apply,
}

impl Settia {
    fn update(&mut self, message: Message) {
        match message {
            Message::BlurMix(v) => {
                self.blur_mix = v;
                // Live pendant le drag : l'île suit via le store (throttlé) et le compositor
                // reçoit la force du blur (throttlé) — à chaque pixel de curseur ce serait
                // brutal pour le système. Appliquer confirme la valeur finale.
                if self.last_blur_write
                    .map(|t| t.elapsed() >= std::time::Duration::from_millis(100))
                    .unwrap_or(true)
                {
                    let path = config_path();
                    let _ = write_settings(&path, self);
                    if let Some(s) = blur_strength(v) {
                        write_blur_strength(s);
                    }
                    self.last_blur_write = Some(std::time::Instant::now());
                }
            }
            Message::Halo(v) => self.halo = v,
            Message::ShapeRest(i) => self.shape_rest = i,
            Message::ShapeDev(i) => self.shape_dev = i,
            Message::AttachedRest(b) => self.attached_rest = b,
            Message::AttachedDev(b) => self.attached_dev = b,
            Message::Smooth(v) => self.smooth = v,
            Message::NotifBackend(b) => self.notif_backend = b,
            Message::LaunchSkwd => {
                // Le sélecteur se ferme seul (sort à la fermeture) — simple spawn, pas de suivi.
                match std::process::Command::new("skwd-wall-v2").spawn() {
                    Ok(_) => self.status = "Sélecteur skwd-wall lancé.".to_string(),
                    Err(e) => self.status = format!("skwd-wall-v2 introuvable : {e}"),
                }
            }
            Message::ToggleWalld => {
                walld_set(!self.walld_on);
                self.walld_on = walld_active();
                self.status = if self.walld_on {
                    "Démon wallpaper actif.".to_string()
                } else {
                    "Démon wallpaper arrêté.".to_string()
                };
            }
            Message::Apply => self.apply(),
        }
    }

    fn shape_row<'a>(msg: fn(usize) -> Message) -> Element<'a, Message> {
        SHAPES.iter().enumerate().fold(
            row![].spacing(6),
            |r, (i, name)| r.push(button(text(*name).size(13)).on_press(msg(i))),
        )
        .into()
    }

    fn view(&self) -> Element<'_, Message> {
        container(
            column![
                text("settia — Paramètres de l'île").size(20),
                text(format!("Fusion glass : {}", self.blur_mix.round() as i64)),
                slider(0.0..=100.0, self.blur_mix, Message::BlurMix),
                text(format!("Rayon du halo (px) : {}", self.halo.round() as i64)),
                slider(10.0..=200.0, self.halo, Message::Halo),
                text(format!("Lissage des couleurs (0 = plat → 100 = bend/franges) : {}", self.smooth.round() as i64)),
                slider(0.0..=100.0, self.smooth, Message::Smooth),
                text(format!("Forme de base (compact) : {}", SHAPES[self.shape_rest])),
                Self::shape_row(Message::ShapeRest),
                checkbox(self.attached_rest).label("Base : collée au bord (sinon espacée, « touche pas le bord »)").on_toggle(Message::AttachedRest),
                text(format!("Forme développée (étendu) : {}", SHAPES[self.shape_dev])),
                Self::shape_row(Message::ShapeDev),
                checkbox(self.attached_dev).label("Développé : collée au bord").on_toggle(Message::AttachedDev),
                checkbox(self.notif_backend).label("Notifications : île privée (pleamar) — sinon le démon système (KDE/GNOME…) les garde").on_toggle(Message::NotifBackend),
                text("Wallpaper (skwd-wall)").size(16),
                text(if self.skwd_present {
                    format!("Démon skwd-walld : {} — plugin skwd-paper-plasma requis sur Plasma", if self.walld_on { "actif" } else { "arrêté" })
                } else {
                    "skwd-wall non installé : sudo dnf copr enable piixini/skwd-wall-v2 && sudo dnf install skwd-wall-v2 skwd-lens skwd-paper-plasma".to_string()
                }).size(13),
                row![
                    if self.skwd_present {
                        button(text("Choisir un wallpaper…")).on_press(Message::LaunchSkwd)
                    } else {
                        button(text("Choisir un wallpaper…"))
                    },
                    if self.skwd_present {
                        button(text(if self.walld_on { "Arrêter le démon" } else { "Lancer le démon" })).on_press(Message::ToggleWalld)
                    } else {
                        button(text("Lancer le démon"))
                    },
                ].spacing(8),
                button(text("Appliquer")).on_press(Message::Apply),
                text(&self.status),
            ]
            .padding(24)
            .spacing(10),
        )
        .width(iced::Length::Fill)
        .height(iced::Length::Fill)
        .style(move |_: &iced::Theme| glass_style(self.scheme, self.blur_mix))
        .into()
    }

    // Persiste dans le store JSON : l'île le suit en direct via son watcher (island.luau),
    // et le retrouve au prochain lancement (§15.4).
    fn apply(&mut self) {
        let path = config_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        self.status = match write_settings(&path, self) {
            Ok(()) => "Appliqué et persisté — l'île suit en direct.".to_string(),
            Err(e) => format!("Erreur d'écriture : {e}"),
        };
        // Valeur finale du compositor : Appliquer = confirmation sans throttle — la force
        // DX suit le slider (toujours écrite : blur demandé en permanence par l'île).
        if let Some(s) = blur_strength(self.blur_mix) {
            write_blur_strength(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let dir = std::env::temp_dir().join(format!("settia-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        let s = Settia {
            blur_mix: 30.0, halo: 60.0,
            shape_rest: 0, shape_dev: 6,
            attached_rest: false, attached_dev: true,
            smooth: 40.0,
            notif_backend: true,
            scheme: 1,
            status: String::new(),
            last_blur_write: None,
            skwd_present: false,
            walld_on: false,
        };
        write_settings(&path, &s).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(json_get_f32(&text, "blur_mix"), Some(30.0));
        assert_eq!(json_get_f32(&text, "halo"), Some(60.0));
        assert_eq!(json_get_f32(&text, "shape_rest"), Some(0.0));
        assert_eq!(json_get_f32(&text, "shape_dev"), Some(6.0));
        assert_eq!(json_get_bool(&text, "attached_rest"), Some(false));
        assert_eq!(json_get_bool(&text, "attached_dev"), Some(true));
        assert_eq!(json_get_f32(&text, "smooth"), Some(40.0));
        assert_eq!(json_get_bool(&text, "notif_backend"), Some(true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn blur_strength_map() {
        // Toujours écrit (blur demandé en permanence par l'île depuis le 12/12) :
        // 0..100 → force 1..15, jamais hors bornes (le hors-plage SEGFAULT KWin).
        assert_eq!(blur_strength(0.0), Some(1));
        assert_eq!(blur_strength(1.0), Some(1));
        assert_eq!(blur_strength(50.0), Some(8));
        assert_eq!(blur_strength(100.0), Some(15));
        // Clamp dur quelle que soit l'entrée.
        assert_eq!(blur_strength(200.0), Some(15));
        assert_eq!(blur_strength(-5.0), Some(1));
    }
}
