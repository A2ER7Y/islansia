//! screen-pixel — mesure pixel-par-pixel de l'écran via l'API KWin ScreenShot2.
//!
//! KWin n'offre ni wlr-screencopy (wlroots) ni ext-image-copy-capture, donc ni grim
//! ni capture.pixel de pleamar ne fonctionnent ici. Cette API D-Bus prend un pipe fd :
//! on crée le pipe, on passe l'extrémité écriture, KWin y écrit un PNG qu'on relit.
//!
//! Usage :
//!   screen-pixel [--screen DP-2] [--rect x,y,w,h] [--grid x0,x1,step,y] [--save out.png]
//! Sortie : `mean\tstd\tn` (+ lignes `x,y,luma` si --grid).

use std::collections::HashMap;
use std::io::Read;
use std::os::unix::io::FromRawFd;

use zvariant::{Fd, Value};

struct Args {
    screen: String,
    window: Option<String>,   // uuid de fenêtre → CaptureWindow au lieu de CaptureScreen
    fps: bool,                // --window-fps : 30 captures chronométrées (plafond polling)
    rect: Option<(u32, u32, u32, u32)>,
    grid: Option<(i32, i32, i32, i32)>,
    save: Option<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        screen: "DP-2".to_string(),
        window: None,
        fps: false,
        rect: None,
        grid: None,
        save: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let vals: Vec<String> = match a.as_str() {
            "--screen" | "--window" | "--window-fps" => vec![it.next().ok_or("argument sans valeur")?],
            "--rect" | "--grid" | "--save" => vec![it.next().ok_or("argument sans valeur")?],
            other => return Err(format!("argument inconnu : {other}")),
        };
        let v = vals.into_iter().next().unwrap();
        match a.as_str() {
            "--screen" => args.screen = v,
            "--window" => args.window = Some(v),
            "--window-fps" => { args.window = Some(v); args.fps = true; }
            "--rect" => {
                let p: Vec<u32> = v
                    .split(',')
                    .map(|s| s.trim().parse::<u32>().map_err(|e| e.to_string()))
                    .collect::<Result<_, _>>()?;
                if p.len() != 4 {
                    return Err("--rect attend x,y,w,h".to_string());
                }
                args.rect = Some((p[0], p[1], p[2], p[3]));
            }
            "--grid" => {
                let p: Vec<i32> = v
                    .split(',')
                    .map(|s| s.trim().parse::<i32>().map_err(|e| e.to_string()))
                    .collect::<Result<_, _>>()?;
                if p.len() != 4 {
                    return Err("--grid attend x0,x1,step,y".to_string());
                }
                args.grid = Some((p[0], p[1], p[2], p[3]));
            }
            "--save" => args.save = Some(v),
            _ => unreachable!(),
        }
    }
    Ok(args)
}

fn luma_of(rgba: &[u8]) -> f64 {
    0.299 * rgba[0] as f64 + 0.587 * rgba[1] as f64 + 0.114 * rgba[2] as f64
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args().map_err(|e| {
        eprintln!("usage : screen-pixel [--screen DP-2] [--rect x,y,w,h] [--grid x0,x1,step,y] [--save out.png]\n{e}");
        e
    })?;

    // Pipe : KWin écrit le PNG dans l'extrémité écriture, on lit l'autre.
    let mut fds = [0i32; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err("pipe() a échoué".into());
    }
    let (read_fd, write_fd) = (fds[0], fds[1]);

    let conn = zbus::blocking::Connection::session()?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "org.kde.KWin",
        "/org/kde/KWin/ScreenShot2",
        "org.kde.KWin.ScreenShot2",
    )?;

    let options: HashMap<&str, Value> = HashMap::new();
    let owned_write = unsafe { std::os::fd::OwnedFd::from_raw_fd(write_fd) };
    let fd_arg = Fd::from(owned_write);

    let call_result: Result<HashMap<String, zvariant::OwnedValue>, zbus::Error> = match &args.window {
        Some(uuid) => proxy.call("CaptureWindow", &(uuid.as_str(), &options, fd_arg)),
        None => proxy.call("CaptureScreen", &(&args.screen, &options, fd_arg)),
    };

    let meta = match call_result {
        Ok(m) => m,
        Err(e) => {
            unsafe { libc::close(read_fd) };
            return Err(format!("CaptureScreen a échoué : {e}").into());
        }
    };

    // --window-fps <uuid> : 30 captures en chaîne, chronométrées → plafond fps du polling
    // CaptureWindow (le chemin couche 2 v1). Sortie : `n\tw×h\tms/capture\tfps`.
    if args.fps {
        let uuid = args.window.clone().unwrap_or_default();
        let t0 = std::time::Instant::now();
        let n = 30u32;
        let (mut cw, mut ch) = (0u32, 0u32);
        for _ in 0..n {
            let mut fds = [0i32; 2];
            if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 { return Err("pipe".into()); }
            let (r, wfd) = (fds[0], fds[1]);
            let owned = unsafe { std::os::fd::OwnedFd::from_raw_fd(wfd) };
            let call: Result<HashMap<String, zvariant::OwnedValue>, zbus::Error> =
                proxy.call("CaptureWindow", &(uuid.as_str(), &options, Fd::from(owned)));
            let m = match call { Ok(m) => m, Err(_) => { unsafe { libc::close(r) }; return Err("CaptureWindow a échoué".into()); } };
            cw = m.get("width").and_then(|v| u32::try_from(v.clone()).ok()).unwrap_or(0);
            ch = m.get("height").and_then(|v| u32::try_from(v.clone()).ok()).unwrap_or(0);
            let mut sink = Vec::new();
            unsafe { std::fs::File::from_raw_fd(r) }.read_to_end(&mut sink)?;
        }
        let dt = t0.elapsed().as_secs_f64();
        let ms = dt * 1000.0 / n as f64;
        println!("{n}\t{cw}×{ch}\t{ms:.1}\t{:.1}", 1000.0 / ms);
        return Ok(());
    }

    let mut bytes = Vec::new();
    {
        let mut reader = unsafe { std::fs::File::from_raw_fd(read_fd) };
        reader.read_to_end(&mut bytes)?;
    }

    eprintln!("meta ({} clés) :", meta.len());
    for (k, v) in &meta {
        eprintln!("  {k} = {v:?}");
    }
    eprintln!("octets reçus : {} ; en-tête : {:02x?}", bytes.len(), &bytes[..bytes.len().min(16)]);

    // Flux brut RGBA8888 premultiplied (QImage::Format 16, type "raw"), stride = largeur×4.
    let get_u32 = |key: &str| -> Result<u32, Box<dyn std::error::Error>> {
        match meta.get(key) {
            Some(v) => Ok(u32::try_from(v.clone())?),
            None => Err(format!("meta sans « {key} »").into()),
        }
    };
    let w = get_u32("width")?;
    let h = get_u32("height")?;
    let stride = get_u32("stride")?;

    let pixel_at = |x: u32, y: u32| -> [u8; 4] {
        let off = (y * stride + x * 4) as usize;
        [bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]
    };

    if let Some(path) = &args.save {
        let mut out = image::RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                out.put_pixel(x, y, image::Rgba(pixel_at(x, y)));
            }
        }
        out.save(path)?;
        eprintln!("png sauvegardé : {path} ({w}×{h})");
    }
    eprintln!("capture : {w}×{h} (stride {stride})");

    let (x0, y0, rw, rh) = args.rect.unwrap_or((0, 0, w, h));
    let mut n = 0u64;
    let mut sum = 0f64;
    let mut sum2 = 0f64;
    for y in y0..(y0 + rh).min(h) {
        for x in x0..(x0 + rw).min(w) {
            let p = pixel_at(x, y);
            let l = luma_of(&p);
            sum += l;
            sum2 += l * l;
            n += 1;
        }
    }
    if n == 0 {
        return Err("rect hors image".into());
    }
    let mean = sum / n as f64;
    let var = sum2 / n as f64 - mean * mean;
    println!("{mean:.2}\t{:.2}\t{n}", var.max(0.0).sqrt());

    if let Some((gx0, gx1, gstep, gy)) = args.grid {
        let mut x = gx0;
        while x <= gx1 && x < w as i32 {
            if x >= 0 && gy >= 0 && gy < h as i32 {
                let p = pixel_at(x as u32, gy as u32);
                println!("{x},{gy},{:.2}", luma_of(&p));
            }
            x += gstep.max(1);
        }
    }
    Ok(())
}
