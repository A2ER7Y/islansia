# Islansia V2 — current state

Doc maintained at every change. Last update: 2026-12-05 (this file: translated 2026-12-12 — the French version is the reference when they diverge).

## Folder contents

| Element | Role | State |
| --- | --- | --- |
| `documentation/architecture-pleamar.md` | Reference spec (1443 lines, read in full) | Reference — do not modify without a technical reason |
| `shell/island.plm` | The island (liquid glass clock bubble, pleamar 0.8.3 @43c1d17) | Delivered, verified by execution |
| `shell/island.luau` | Persistence: applies `settings.json` at startup + live watcher | Delivered, verified (restart 100/45 kept, live watcher 30/60 ✓) |
| `launch.sh` | Island launcher (+ idempotent store setup) | Delivered, real-tested |
| `settia/` | Settings app (Rust/iced 0.14, standard window — spec §10/§2) | Delivered, build + window + unit test |

## shell/island.plm — what it does today

- **Clock bubble**: time (compact) + date (extended), via `service clock` (permission `services: "clock"`).
- **Compact ⇄ extended**: click on the bubble (`on press bulle { toggle open }`), leaving the halo closes it (`on away halo_zone for 300ms`). Desynced springs `~lively`/`~calm`/`~quick` with natural overshoot. Compact 320×50.4 / extended 665.6×108 (percent of screen, `sh=1440` hardcoded — see Limitations).
- **Light halo**: edges light up only near the cursor — the bubble's stroke clipped to an ellipse of radius `halo` (= 40 px, constant across modes) centered on the closest point (`sx/sy` clamped). `prox` driven by `enter`/`away` (reliable — `cursor.x/y` freezes outside the interactive zone, distance ramp abandoned).
- **Theme**: follows the system via the builtin fact `color.scheme` (freedesktop portal, live: 1 = dark, 2 = light, 0 = no preference → dark fallback). Background, text and light border switch together via `mix()`.
- **Transparency**: uniform gray background at **50 %** around the clock, island and content pill included (user request); when extended, clock and date live in the **small content pill** (`opacity: 50% * content`, sized to measured content: 110×58 px, **anchored at its final position** `cy_pill = gap + he/2 + 3` — otherwise its top edge swept across the bubble during the opening spring, a bright line experienced as a "color bug"), light stroke sp in the halo, no cursor nor press (clicks pass through to the fK shapes — proven on the harness: open 1→0 on pill click). `ripple: 0%` everywhere (the light ring on click, ~112, was perceived as a color flash; the % drives flex, not brightness — only 0 cuts it, doc §11).
- **Glass**: `glass: if(blur_mix < 1, 20, min(60 + blur_mix * 0.4, 100)) * 1%` — KWin blur is only requested if `glass × opacity ≥ 30` (doc §11) and the protocol (ext-background-effect) is **binary: one region, no dosage** → a switch, not a ramp. Placed at blur_mix ≥ 1: **0 = pure (glass 20, no blur), from 1 = blur active** (measured: blur_mix=2 → std 1.0 = smoothed background) → near-linear rise carried by the smoke/tint veil. History: ramp (28+0.72×) → blur at 44 (dead zone observed); then min(20+4×) → blur at 10 (visible jump, "not linear"). `blur_mix` (0 → 100) = pure ↔ frosted/blur: `frost: blur_mix * 1%` (real only with lens; ignored on KWin without capture), **`smoke`/`milk` = `(20 + blur_mix × 0.8)` per theme — 20 % veil floor around the clock + linear ramp to 100 % ("the veil must always be there at 20 %"; verified: at 0 the interior (16,19,21) carries the veil vs wallpaper (6,12,17))**, `tint: blur_mix * 20%` (0 % when pure → 20 % at full), **`refraction: smooth × 1.5%`, `dispersion: smooth × 1.2%`** (adjustable smoothing: the glass bend/fringes were the source of the observed "noise" — 150/120 → interior sd 12.5 + bright fringes 142; 0 → 3.7; default `smooth: 40` ≈ 60/48, smooth on uniform wallpaper and keeps a hint of glass), `ripple: 0%`, shadow 0,10,22,30%.
- **Facts**: `open`, `blur_mix`, `halo`, `smooth` (smoothing 0–100: drives refraction/dispersion, default 40), `shape_rest` + `shape_dev` (shape per mode: base = compact, extended = développé; 0 pill · 1 square · 2 circle · 3 oval · 4 diamond · 5 trapezoid · 6 inverted trapezoid — defaults: base pill, extended inverted trapezoid; **one body per shape** with `show: shape_eff == k` on the body, `shape_eff = if(open, shape_dev, shape_rest)`: within one body the shapes merge into a single silhouette and `show:` does not remove them from it, the KWin blur would follow the merged rectangle; twin light strokes s0–s6), `attached_rest` + `attached_dev` (edge-attached per mode; default false everywhere = base "doesn't touch the edge", spaced ≈13 px) — changeable via `pleamar --say island "fact <n> <v>"` or the store.
- **Settings button** (extended, right side, bx = cx + we×36 %): 50 % glass circle + ⚙ glyph + halo stroke, `on press btn_settia { emit open_settia }` → the logic does a **toggle**: 1st click = `spawn` settia, re-click = `kill(id)` (tracking reset to nil in `on_exit` — window closed by hand → clean restart; verified live emit ×3: launch→kill→relaunch). Symlink `~/.local/bin/settia` created by launch.sh (path with a space cannot be declared in `permissions { run: }`).

## launch.sh

Refuses a second instance of the same stem (§4.1), purges the orphan socket (ECONNREFUSED otherwise), requires the graphical session, logs to `~/.local/state/islansia/island.log`, failure = log shown + exit 1. Overrides: `ISLANSIA_PLEAMAR`, `ISLANSIA_SCENE_FILE`. Creates the store idempotently at launch (`~/.config/islansia/settings.json` if absent + symlink into `~/.local/share/pleamar/island/`). Stop: `~/Téléchargements/Islansia-amont/pleamar/target/release/pleamar --say island quit`.

## Settings persistence (§15.4)

`~/.config/islansia/settings.json` = **single source** (`{"blur_mix":N,"halo":N}`), symlinked into the scene folder `~/.local/share/pleamar/island/settings.json` (quirks recipe: `path_in` validates the name only, the symlink is followed, watcher on the target too). `shell/island.luau` applies the file at startup (`sys.ask("files.read", FILE, "json")` → `fact.blur_mix` / `fact.halo`) and follows it live via `sys.watch` (mtime poll ~4 Hz). settia writes it atomically (tmp + rename). Verified: restart → 100/45 kept; file edit → live watcher 30/60 applied ✓.

## settia — Settings app

- Standard window (iced 0.14, Wayland) titled "settia", 560×540 (470 → the smoothing slider pushed Apply off-screen, observed bug), **translucent fusion glass, veil synced with the island**: `window.transparent` + program `style` at `background_color: Color::TRANSPARENT` (without it iced clears the framebuffer with the opaque theme background ≈(43,45,49) → 100 % opaque, observed bug) + container `glass_style(scheme, blur_mix)`: **constant alpha 0.5 + color = mix(c_fill, smoke_dark, blur_mix/100)** — gray #1d1d1f at 0 → dark smoke ≈(10,10,12) at 100, like the island's smoke (direction verified: (42,42,45)@0 → (15,15,18)@100), recomputed live from the slider. Alpha-channel verified (spectacle -a): corner 0, interior translucent, widgets/text 1 ✓. IM srgba rendering: alpha ≈1/3 whatever the requested 0.5 and color ≈×1.5 (premultiply/linear-sRGB pipeline factor, constant — the visual remains a correct translucent veil). No compositor blur (iced does not set the ext-background-effect hint).
- Sliders `blur_mix` (0 = pure liquid glass → 100 = frosted/blur), `halo` (10–200) and **`smooth`** (color smoothing 0 = flat → 100 = glass bend/fringes); **two rows of 7 shape buttons** (base = compact, extended = développé: pill, square, circle, oval, diamond, trapezoid, inverted trap.); **two edge-attached checkboxes** (one per mode — default: base "doesn't touch the edge", spaced); **Apply** button writes the JSON store atomically (tmp + rename) — the island follows live via its watcher, and finds it back on restart.
- At startup: reads the store first (IPC probe fallback), shows the system theme (`color.scheme`, system read not persisted), warns if the island is not running.
- Build: `cargo build --release` in `settia/` (binary `settia/target/release/settia`). Binary override: `ISLANSIA_PLEAMAR`. Unit test (`json_round_trip`) via `cargo test`.

## Verifications done by execution (05/12)

- `--check` OK at every lot; `--say get/fact` probes; harness `--record/--mouse/--seconds/--film` (**without IPC socket** — probes impossible, verify by TSV/pixels; **screen.width = 1280 in --film**, adapt coordinates); spectacle captures + pixel measurements (blob diffs, ASCII).
- Island: compact w=320 h=50.4 / extended 665.6×108; `prox` enter→1, away→0 (stays 0); edges lit only within radius 40 of the closest point (film); background black (36,36,38) / white (216,217,221); transparency 50 % (51,51,54) / 80 % (39,39,40).
- settia: build OK (238 crates), 522×450 window rendered on DP-2, stable process; the IPC path (read + apply) = `--say` commands proven identical. **Not automated**: slider drag and Apply click (no GUI driver in this env — validate by hand).

## Known limitations

- `sh = 1440` hardcoded: `screen.height` = height of the **surface** (160), not the monitor — measured on 0.8.3 despite the doc; generalize when the adapter exposes the monitor size.
- `screens: "DP-2"` pinned (#55) — screen choice by name to be done via Settings.
- KWin without `wlr-screencopy`: no live bend (lens); the glass = fill + tint + border; compositor blur not requested (< 30).
- 160 px surface strip anchored top; clicking in the halo margin (invisible zone) does nothing (tracking trade-off).
- Hot reload keeps runtime values of facts — a new default only takes effect after restart.

## Useful IPC

`pleamar --say island "get <fact|prop>"` (w, h, act, content, prox, open, blur_mix, halo, color.scheme) · `"fact <n> <v>"` · `"press bulle"` · `"quit"`. Supported verbs: emit, fact, text, submit, focus, get, describe, press, hold, drag, wheel, type, key, wait, watch, hello, probe, quit.
