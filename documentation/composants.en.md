# Registry of components created for the project (v1.0.a — unverified)

> R2: a `.a` version = not verified by the user. Proposed names follow the family
> convention (suffix `-tia`, like settia/omnitia/androitia); validation is up to the user.
>
> Two goals: ① spot what can go to its own GitHub (tool reusable outside Islansia,
> upstream contribution, standalone license); ② name every component.

| Proposed name | Component | Path | Nature | Role | Own GitHub? | Status |
|---|---|---|---|---|---|---|
| **Captia** | Screen pixel measurement tool | `tools/screen-pixel/` (Rust, cargo) | Standalone tool | mean/std/luma per rect/grid + `--save` PNG via the KWin ScreenShot2 API (pipe fd, raw RGBA8888) | **Yes** — generic, useful to any KDE/Wayland project, zero Islansia dependency | delivered, measurements done (12/12) |
| **Kwinshot** | pleamar's KWin capture backend | `pleamar/src/platform/kwin_screenshot.rs` (+ `wayland.rs`, `capture.rs` fallbacks) | Upstream pleamar patch | backdrop capture (lens) + `capture.pixel` fallback via D-Bus ScreenShot2 when wlr-screencopy/ext-image-copy-capture are missing | **Yes, as an upstream PR** — fills a pleamar gap on Plasma, benefits every pleamar user on KDE | delivered and measured (live lens, capture.pixel ok) |
| **Bantia** | Probe bench | `shell/probe_audio.plm` · `probe_notifications.{plm,luau}` · `probe_blur.{plm,luau}` · `probe_stripes.plm` | Test benches | verification by execution of services (audio, notifs, blur) and measurement patterns | No — internal project tooling | delivered |
| settia | Settings app | `settia/` (Rust/iced 0.14) | App | island settings, JSON persistence, "Fusion glass" sync → DX BlurStrength, veil/blur/rounded corners | Maybe someday (already a standalone crate) | existing, enriched 12/12 |
| — (scene, not a component) | Island | `shell/island.{plm,luau}` | pleamar scene + logic | shell: clock, player (L1), notifs, halo, glass | No — it is the product itself | in progress |

## Naming notes

- **Captia**: *capture* + `-tia`. Natural peer of settia (one tunes, the other measures).
- **Kwinshot**: *KWin* + *screenshot*. Short name for the backend; stays inside pleamar
  until the upstream PR.
- **Bantia**: *banc* (test bench) + `-tia`. Groups current and future probes.
- Probes stay internal files: the name designates them collectively ("the Bantia bench"),
  not as a separate repo.

## Associated rules

- Every new component created is added here at creation time (name, path, nature, role,
  GitHub extractability, status).
- A "own GitHub = Yes" component must be buildable/testable alone (its own `cargo test`
  or documented measurement protocol) before extraction.
- No component is published or extracted without the user's explicit approval.
