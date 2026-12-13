//! zkde-spike — spike transport couche 2 (Islansia).
//! ① énumère les fenêtres KDE via org_kde_plasma_window_management (window_with_uuid),
//! ② crée un stream zkde_screencast sur une fenêtre (uuid) → node PipeWire,
//! ③ lit UNE frame SHM via PipeWire et l'écrit en PPM (preuve pixel).
//!
//! Usage : zkde-spike list
//!         zkde-spike grab <sous-chaîne app_id ou titre> <sortie.ppm>

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use wayland_client::backend::ObjectId;
use wayland_client::protocol::wl_compositor;
use wayland_client::protocol::wl_output;
use wayland_client::protocol::wl_registry;
use wayland_client::protocol::wl_shm;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, delegate_noop};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

// Ré-export racine : le code généré référence `super::wayland_client` (structure
// identique à wayland-protocols : mod → client → __interfaces).
pub(crate) use wayland_client;

mod screencast_proto {
    pub mod client {
        use crate::wayland_client;
        use wayland_client::protocol::wl_output;   // stream_window/output référencent wl_output
        pub mod __interfaces {
            use wayland_client::protocol::__interfaces::*;
            wayland_scanner::generate_interfaces!("protocols/zkde-screencast-unstable-v1.xml");
        }
        use self::__interfaces::*;
        wayland_scanner::generate_client_code!("protocols/zkde-screencast-unstable-v1.xml");
    }
}
mod window_proto {
    pub mod client {
        use crate::wayland_client;
        use wayland_client::protocol::wl_output;
        use wayland_client::protocol::wl_surface;   // set_minimized_geometry référence wl_surface
        pub mod __interfaces {
            use wayland_client::protocol::__interfaces::*;
            wayland_scanner::generate_interfaces!("protocols/plasma-window-management.xml");
        }
        use self::__interfaces::*;
        wayland_scanner::generate_client_code!("protocols/plasma-window-management.xml");
    }
}

use screencast_proto::client::zkde_screencast_stream_unstable_v1::ZkdeScreencastStreamUnstableV1;
use screencast_proto::client::zkde_screencast_unstable_v1::ZkdeScreencastUnstableV1;
use window_proto::client::org_kde_plasma_window::OrgKdePlasmaWindow;
use window_proto::client::org_kde_plasma_window_management::OrgKdePlasmaWindowManagement;

#[derive(Default, Clone)]
struct Win {
    uuid: String,
    title: String,
    app_id: String,
}

#[derive(Default)]
struct State {
    manager: Option<OrgKdePlasmaWindowManagement>,
    screencast: Option<ZkdeScreencastUnstableV1>,
    compositor: Option<wl_compositor::WlCompositor>,
    xdg_wm: Option<xdg_wm_base::XdgWmBase>,
    shm: Option<wl_shm::WlShm>,
    outputs: Vec<wl_output::WlOutput>,
    windows: Arc<Mutex<HashMap<String, Win>>>,   // uuid → fiche
    id_to_uuid: Arc<Mutex<HashMap<ObjectId, String>>>,   // objet fenêtre → uuid (user data () imposé par le générateur)
    order: Arc<Mutex<Vec<String>>>,              // uuids dans l'ordre d'arrivée
    stream_node: Arc<Mutex<Option<u32>>>,        // node PipeWire annoncé par `created`
    stream_error: Arc<Mutex<Option<String>>>,    // `failed`
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            match interface.as_str() {
                "org_kde_plasma_window_management" => {
                    let v = version.min(17);
                    state.manager = Some(registry.bind::<OrgKdePlasmaWindowManagement, _, _>(name, v, qh, ()));
                    println!("global org_kde_plasma_window_management v{version} (bind v{v})");
                }
                "zkde_screencast_unstable_v1" => {
                    let v = version.min(6);
                    state.screencast = Some(registry.bind::<ZkdeScreencastUnstableV1, _, _>(name, v, qh, ()));
                    println!("global zkde_screencast_unstable_v1 v{version} (bind v{v})");
                }
                "wl_output" => {
                    let o = registry.bind::<wl_output::WlOutput, _, _>(name, version.min(2), qh, ());
                    state.outputs.push(o);
                }
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(name, version.min(4), qh, ()));
                }
                "xdg_wm_base" => {
                    state.xdg_wm = Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(name, version.min(2), qh, ()));
                }
                "wl_shm" => {
                    state.shm = Some(registry.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<OrgKdePlasmaWindowManagement, ()> for State {
    fn event(
        state: &mut Self,
        _: &OrgKdePlasmaWindowManagement,
        event: window_proto::client::org_kde_plasma_window_management::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use window_proto::client::org_kde_plasma_window_management::Event as E;
        match event {
            E::WindowWithUuid { uuid, .. } => {
                let mut wins = state.windows.lock().unwrap();
                wins.entry(uuid.clone()).or_insert_with(|| Win { uuid: uuid.clone(), ..Default::default() });
                state.order.lock().unwrap().push(uuid);
            }
            _ => {}
        }
    }
}

impl Dispatch<OrgKdePlasmaWindow, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &OrgKdePlasmaWindow,
        event: window_proto::client::org_kde_plasma_window::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use window_proto::client::org_kde_plasma_window::Event as E;
        let uuid = state.id_to_uuid.lock().unwrap().get(&proxy.id()).cloned().unwrap_or_default();
        let mut wins = state.windows.lock().unwrap();
        let w = wins.entry(uuid).or_default();
        match event {
            E::TitleChanged { title } => w.title = title,
            E::AppIdChanged { app_id } => w.app_id = app_id,
            _ => {}
        }
    }
}

impl Dispatch<ZkdeScreencastUnstableV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZkdeScreencastUnstableV1,
        _: screencast_proto::client::zkde_screencast_unstable_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZkdeScreencastStreamUnstableV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZkdeScreencastStreamUnstableV1,
        event: screencast_proto::client::zkde_screencast_stream_unstable_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use screencast_proto::client::zkde_screencast_stream_unstable_v1::Event as E;
        match event {
            E::Created { node } => {
                println!("stream créé → node PipeWire {node}");
                *state.stream_node.lock().unwrap() = Some(node);
            }
            E::Failed { error } => {
                println!("stream ÉCHOUÉ : {error}");
                *state.stream_error.lock().unwrap() = Some(error);
            }
            E::Serial { object_serial_hi, object_serial_low } => {
                println!("serial PipeWire : {object_serial_hi:08x}{object_serial_low:08x}");
            }
            E::Closed => println!("stream fermé par le serveur"),
            _ => {}
        }
    }
}

delegate_noop!(State: ignore wl_output::WlOutput);
delegate_noop!(State: ignore wl_compositor::WlCompositor);
delegate_noop!(State: ignore xdg_wm_base::XdgWmBase);
delegate_noop!(State: ignore xdg_surface::XdgSurface);
delegate_noop!(State: ignore xdg_toplevel::XdgToplevel);
delegate_noop!(State: ignore wayland_client::protocol::wl_surface::WlSurface);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wayland_client::protocol::wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wayland_client::protocol::wl_buffer::WlBuffer);

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "list".to_string());

    let conn = Connection::connect_to_env().expect("WAYLAND_DISPLAY requis");
    let display = conn.display();
    let mut eq = conn.new_event_queue();
    let qh = eq.handle();
    let _registry = display.get_registry(&qh, ());
    let mut state = State::default();
    eq.roundtrip(&mut state).unwrap();

    let (Some(manager), Some(screencast)) = (state.manager.clone(), state.screencast.clone()) else {
        eprintln!("protocoles absents (manager/screencast) — KWin requis");
        std::process::exit(2);
    };

    // Première rafale : laisse arriver window_with_uuid.
    for _ in 0..3 { eq.roundtrip(&mut state).unwrap(); }

    // Pour chaque uuid : objet fenêtre → titre/app_id.
    let uuids = state.order.lock().unwrap().clone();
    println!("{} fenêtres annoncées", uuids.len());
    for uuid in &uuids {
        let w = manager.get_window_by_uuid(uuid.clone(), &qh, ());
        state.id_to_uuid.lock().unwrap().insert(w.id(), uuid.clone());
    }
    for _ in 0..3 { eq.roundtrip(&mut state).unwrap(); }

    {
        let wins = state.windows.lock().unwrap();
        for (i, uuid) in uuids.iter().enumerate() {
            let w = &wins[uuid];
            println!("  [{i}] {} · {} · {}", w.app_id, w.title, uuid);
        }
    }

    if mode == "grab-output" {
        // Isolation : stream_output (premier wl_output) — teste manager+pipewire sans lookup uuid.
        let out = state.outputs.first().cloned().expect("pas de wl_output");
        let _stream = screencast.stream_output(&out, 1, &qh, ());
        for _ in 0..10 {
            eq.roundtrip(&mut state).unwrap();
            if state.stream_node.lock().unwrap().is_some() || state.stream_error.lock().unwrap().is_some() {
                break;
            }
        }
        if let Some(err) = state.stream_error.lock().unwrap().clone() {
            eprintln!("échec du stream output : {err}");
            std::process::exit(4);
        }
        let node = match *state.stream_node.lock().unwrap() {
            Some(n) => n,
            None => {
                eprintln!("stream_output : ni created ni failed — le manager/pipewire est muet");
                std::process::exit(5);
            }
        };
        match grab_one_frame(node, "/home/a2er7y/.hermes/cache/scratch/zkde-output.ppm") {
            Ok(msg) => println!("{msg}"),
            Err(e) => {
                eprintln!("pipewire : {e}");
                std::process::exit(6);
            }
        }
        return;
    }
    if mode != "grab" {
        return;
    }
    let pat = std::env::args().nth(2).unwrap_or_default().to_lowercase();
    let out = std::env::args().nth(3).unwrap_or_else(|| "/tmp/zkde-frame.ppm".to_string());

    let wins = state.windows.lock().unwrap();
    let target = uuids.iter().find_map(|uuid| {
        let w = &wins[uuid];
        (w.app_id.to_lowercase().contains(&pat) || w.title.to_lowercase().contains(&pat)).then(|| w.uuid.clone())
    });
    let Some(uuid) = target else {
        eprintln!("aucune fenêtre ne matche « {pat} »");
        std::process::exit(3);
    };
    drop(wins);
    println!("cible : {uuid}");

    // KWin associe un client à son .desktop via l'app_id d'un toplevel : sans surface,
    // stream_window reste lettre morte (mesuré : ni created ni failed). Toplevel 1×1
    // déclaré « zkde-spike » (desktop file posé dans ~/.local/share/applications).
    let (compositor, xdg_wm) = (state.compositor.clone().unwrap(), state.xdg_wm.clone().unwrap());
    let surface = compositor.create_surface(&qh, ());
    let xdg_surf = xdg_wm.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surf.get_toplevel(&qh, ());
    toplevel.set_app_id("zkde-spike".to_string());
    toplevel.set_title("zkde-spike".to_string());
    surface.commit();
    eq.roundtrip(&mut state).unwrap();

    // Un toplevel non mappé ne suffit pas : buffer SHM 1×1 opaque + commit → fenêtre
    // réelle pour KWin (sinon le client n'a pas d'identité exploitable côté compositeur).
    let shm = state.shm.clone().unwrap();
    let fd = unsafe { libc::memfd_create(c"zkde-spike-shm".as_ptr(), 0) };
    assert!(fd >= 0, "memfd_create");
    unsafe {
        libc::ftruncate(fd, 4);
        let map = libc::mmap(std::ptr::null_mut(), 4, libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
        if map != libc::MAP_FAILED {
            std::ptr::write_bytes(map as *mut u8, 0xff, 4);
            libc::munmap(map, 4);
        }
    }
    let pool = shm.create_pool(unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) }, 4, &qh, ());
    let buffer = pool.create_buffer(0, 1, 1, 4, wl_shm::Format::Argb8888, &qh, ());
    surface.attach(Some(&buffer), 0, 0);
    surface.damage(0, 0, 1, 1);
    surface.commit();
    for _ in 0..3 { eq.roundtrip(&mut state).unwrap(); }

    // ② stream_window : pointer = 1 (hidden).
    let _stream = screencast.stream_window(uuid.clone(), 1, &qh, ());
    for _ in 0..6 {
        eq.roundtrip(&mut state).unwrap();
        if state.stream_node.lock().unwrap().is_some() || state.stream_error.lock().unwrap().is_some() {
            break;
        }
    }
    if let Some(err) = state.stream_error.lock().unwrap().clone() {
        eprintln!("échec du stream : {err}");
        std::process::exit(4);
    }
    let node = match *state.stream_node.lock().unwrap() {
        Some(n) => n,
        None => {
            eprintln!("ni `created` ni `failed` reçus — blocage (desktop file manquant ?)");
            std::process::exit(5);
        }
    };

    // ③ PipeWire : une frame SHM → PPM.
    match grab_one_frame(node, &out) {
        Ok(msg) => println!("{msg}"),
        Err(e) => {
            eprintln!("pipewire : {e}");
            std::process::exit(6);
        }
    }
}

/// Connecte un stream PipeWire au node, négocie Raw BGRA/RGBA, sauve la 1ʳᵉ frame en PPM.
fn grab_one_frame(node: u32, out_path: &str) -> Result<String, String> {
    use pipewire as pw;
    use pw::spa::pod::Pod;

    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None).map_err(|e| e.to_string())?;
    let context = pw::context::ContextRc::new(&mainloop, None).map_err(|e| e.to_string())?;
    let core = context.connect_rc(None).map_err(|e| e.to_string())?;

    struct Ud {
        w: u32,
        h: u32,
        fourcc: u32,
        done: bool,
    }
    let ud = std::rc::Rc::new(std::cell::RefCell::new(Ud { w: 0, h: 0, fourcc: 0, done: false }));
    let out_owned = out_path.to_string();

    let stream = pw::stream::StreamBox::new(
        &core,
        "zkde-spike",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )
    .map_err(|e| e.to_string())?;

    let ud2 = ud.clone();
    let ud3 = ud.clone();
    let ml_weak = mainloop.downgrade();
    let _listener = stream
        .add_local_listener_with_user_data(())
        .param_changed(move |_, _, id, param| {
            let Some(param) = param else { return };
            if id != pw::spa::param::ParamType::Format.as_raw() { return; }
            let Ok((mt, mst)) = pw::spa::param::format_utils::parse_format(param) else { return };
            if mt != pw::spa::param::format::MediaType::Video || mst != pw::spa::param::format::MediaSubtype::Raw {
                return;
            }
            let mut info = pw::spa::param::video::VideoInfoRaw::default();
            if info.parse(param).is_ok() {
                let mut u = ud2.borrow_mut();
                u.w = info.size().width;
                u.h = info.size().height;
                u.fourcc = info.format().as_raw();
                println!("format négocié : {}x{} fourcc 0x{:x}", u.w, u.h, u.fourcc);
            }
        })
        .process(move |stream, _| {
            let mut u = ud3.borrow_mut();
            if u.done {
                return;
            }
            let Some(mut buffer) = stream.dequeue_buffer() else { return };
            let datas = buffer.datas_mut();
            if datas.is_empty() {
                return;
            }
            let d = &mut datas[0];
            let chunk_size = d.chunk().size() as usize;
            let stride = d.chunk().stride() as usize;
            let Some(bytes) = d.data() else {
                println!("buffer non mappable (dmabuf ?) — type {:?}", d.type_());
                return;
            };
            let (w, h) = (u.w as usize, u.h as usize);
            if w == 0 || h == 0 || bytes.len() < chunk_size {
                return;
            }
            // BGRA/RGBA/BGRx → RGB (PPM P6)
            let mut rgb = Vec::with_capacity(w * h * 3);
            let is_bgr = true; // KWin sert du BGRx/BGRA en SHM ; l'ordre exact est validé au rendu
            for row in 0..h {
                let base = row * stride;
                for col in 0..w {
                    let o = base + col * 4;
                    if o + 3 > bytes.len() { break; }
                    let (c0, c2) = if is_bgr { (bytes[o + 2], bytes[o]) } else { (bytes[o], bytes[o + 2]) };
                    rgb.push(c0);
                    rgb.push(bytes[o + 1]);
                    rgb.push(c2);
                }
            }
            let mut f = match std::fs::File::create(&out_owned) {
                Ok(f) => f,
                Err(e) => {
                    println!("écriture {} : {}", out_owned, e);
                    return;
                }
            };
            let _ = write!(f, "P6\n{} {}\n255\n", w, h);
            let _ = f.write_all(&rgb);
            println!("frame {}x{} → {} ({} octets)", w, h, out_owned, rgb.len());
            u.done = true;
            if let Some(ml) = ml_weak.upgrade() {
                ml.quit();
            }
        })
        .register()
        .map_err(|e| e.to_string())?;

    // EnumFormat : Raw, formats RGBA/BGRA/RGBx/BGRx, taille 1..4096, fps libre.
    let obj = pw::spa::pod::object!(
        pw::spa::utils::SpaTypes::ObjectParamFormat,
        pw::spa::param::ParamType::EnumFormat,
        pw::spa::pod::property!(
            pw::spa::param::format::FormatProperties::MediaType,
            Id,
            pw::spa::param::format::MediaType::Video
        ),
        pw::spa::pod::property!(
            pw::spa::param::format::FormatProperties::MediaSubtype,
            Id,
            pw::spa::param::format::MediaSubtype::Raw
        ),
        pw::spa::pod::property!(
            pw::spa::param::format::FormatProperties::VideoFormat,
            Choice, Enum, Id,
            pw::spa::param::video::VideoFormat::BGRA,
            pw::spa::param::video::VideoFormat::BGRA,
            pw::spa::param::video::VideoFormat::RGBA,
            pw::spa::param::video::VideoFormat::BGRx,
            pw::spa::param::video::VideoFormat::RGBx,
        ),
        pw::spa::pod::property!(
            pw::spa::param::format::FormatProperties::VideoSize,
            Choice, Range, Rectangle,
            pw::spa::utils::Rectangle { width: 640, height: 480 },
            pw::spa::utils::Rectangle { width: 1, height: 1 },
            pw::spa::utils::Rectangle { width: 4096, height: 4096 }
        ),
        pw::spa::pod::property!(
            pw::spa::param::format::FormatProperties::VideoFramerate,
            Choice, Range, Fraction,
            pw::spa::utils::Fraction { num: 30, denom: 1 },
            pw::spa::utils::Fraction { num: 0, denom: 1 },
            pw::spa::utils::Fraction { num: 240, denom: 1 }
        ),
    );
    let values: Vec<u8> = pw::spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &pw::spa::pod::Value::Object(obj),
    )
    .map_err(|e| format!("pod: {e:?}"))?
    .0
    .into_inner();
    let mut params = [Pod::from_bytes(&values).ok_or("pod invalide").map_err(String::from)?];

    stream
        .connect(
            pw::spa::utils::Direction::Input,
            Some(node),
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(|e| format!("connect: {e}"))?;

    // Timeout 8 s : iterate borné + deadline (le Weak de MainLoopRc n'est pas Send → pas de thread de garde).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while std::time::Instant::now() < deadline && !ud.borrow().done {
        mainloop.loop_().iterate(pw::loop_::Timeout::Finite(std::time::Duration::from_millis(100)));
    }
    let _ = &mainloop;   // keep-alive explicite

    let u = ud.borrow();
    if u.done {
        Ok(format!("OK — frame capturée dans {out_path}"))
    } else {
        Err("aucune frame en 8 s (stream ouvert mais rien reçu)".to_string())
    }
}
