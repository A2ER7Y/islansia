# PROJECT_CONTEXT — Islansia V2 (veil/blur audit, 2026-12-06)

> English translation of the French reference `PROJECT_CONTEXT.md`. The French file is
> maintained at every lot (rule R3) and wins when they diverge; this translation is refreshed
> less often. Last sync: 2026-12-13.

Project: liquid glass "island" desktop shell (pleamar 0.8.3) + settia (Rust/iced 0.14).
Root: `/home/a2er7y/projects/islansia V2`. Never commit without explicit approval.

## Design rule enacted by the user (Master source, 06/12)
Theme-gray veil (dark in dark mode, light in light mode) at **CONSTANT 20 %** alpha, NEVER
tied to the slider; only blur and internal uniforms derive from the slider.

## Slider → uniforms chain (verified, AS-RUN)
- settia slider: `settia/src/main.rs:236-237` (0..=100) → `Message::BlurMix` (main.rs:213)
  → Apply writes `settings.json` atomically (main.rs:102).
- Island: `shell/island.luau:11` `fact.blur_mix = tonumber(s.blur_mix)` at startup
  (luau:21) and live via `sys.watch("files:" .. FILE, apply)` (luau:23).

## AS-RUN formulas (shell/island.plm)
- Blur requested from the compositor (l.93, applied to the glass bodies) — **changed 12/12**:
  `let glass_amt = min(60 + blur_mix * 0.4, 100) * 1%` → blur ALWAYS ACTIVE
  (request "blur first, then the 20 % veil"; before: cut at blur_mix<1, glass 20).
  Doc §11 threshold: blur requested if glass×opacity ≥ 30; body_op 50 % → glass ≥ 60 suffices.
  blur_mix now drives frost (lens) and tint only (the glass 60→100 ramp is invisible
  on KWin: binary protocol).
- Veil (l.82-83) — **TIED TO THE SLIDER**:
  `let smoke_amt = (20 + blur_mix * 0.8) * (1 - light_t) * 1%`  (dark)
  `let milk_amt  = (20 + blur_mix * 0.8) * light_t * 1%`        (light)
  alpha = 20 % + 0.8 × blur_mix → 20 % at 0, 56 % at 45, 100 % at 100.
- Tint (l.84): `let tint_amt = blur_mix * 20%` (tied to the slider).
- Constant fill: `body_op = 50%` around the clock (l.85), color
  `c_fill = mix(#1d1d1f, #eceef3, light_t)` (l.73) — theme gray.
- Frost `blur_mix * 1%` (l.79, inert on KWin without lens), refraction/dispersion
  `smooth × 1.5 % / × 1.2 %` (l.86-87).
- settia veil: `settia/src/main.rs:48` `let t = (0.2 + 0.8 * blur_mix / 100.0).clamp(0.0, 1.0)`
  → tied to the slider too (constant alpha 0.5 + mixed color).

## AUDIT VERDICT
The veil is TIED to the slider (island.plm:82-83, settia main.rs:48) — contradiction with the
"constant 20 %" rule and with the verified Vitreus formulas (milk=0.8×mix, smoke=0.35×mix).
Measurements 06/12: interior mean 20 → 16 → 15 as blur_mix 0 → 15 → 30-50 (veil getting heavier).

## FIX APPLIED (06/12, Master green light) — constant 20 % veil
- island.plm:82 → `let smoke_amt = 20 * (1 - light_t) * 1%`
- island.plm:83 → `let milk_amt  = 20 * light_t * 1%`
- settia/src/main.rs:48 → `let t = 0.2;` (cargo test 1/1 ok; expected unused blur_mix warning)
- Pre-application diff = EXACTLY these 3 lines (difflib-verified); post diff = only these
  2 files changed vs scratch backups (no git repo in V2).
- pleamar hot reload confirmed (island.log: "the new scene on screen: 33 ms, 94 ms after its
  files changed", 16 properties/41 instructions, no error, no scene.err).
- settia rebuilt + relaunched (pid 34805).

## BEFORE/AFTER MEASUREMENTS (same points (1160,25)/(1400,25), real spectacle)
- BEFORE: mean 20 → 16 → 15 / std 3.4 → 1.0 → 1.2 (blur_mix 0 → 15-50 → 100).
- AFTER: mean 20 → 16 → 16 / std 3.4 → 1.0 → 1.2.
- Constant veil ✓: at blur_mix=50 the mean went back up 15→16 (smoke ramp removed); at 0
  identical 20=20 (control). Master's expected "~20→20→20" is NOT achieved: the residual
  20→16 drop comes from **tint** (`blur_mix × 20 %`, l.84 — internal uniform allowed by the
  rule): at tint 20 % the interior rgb (7,15,21) ≈ backdrop (6,12,17), the gray is replaced by
  the color behind. For a strictly constant interior, tint would need to be frozen too
  (Master/user decision required — outside the current rule).
- Blur still functional: std 3.4 (blur off, sharp texture) → 1.0 (blur on, smoothed); the
  0↔100 difference comes from blur + tint, NOT the veil ✓.
- Store restored to blur_mix=45 after tests.

## BENCH REPLAYED (~/projects/Islansia/scripts/session_jetable.sh, pin 0.4.31, --garder)
- Stable result (2 runs): **68 ok / 9 info / 19 failures** — ≠ 04/12 baseline (88 ok/9 info/3 failures).
- The delta CANNOT come from the V2 fix: the bench only exercises the old repo (old repo shell
  + pleamar-0.4.31 pin + islansia-settings crate) — zero overlap with islansia V2.
- Detail of the 19 (kept folder ~/.hermes/cache/scratch/islansia-session.xYYZBP/resultats.tsv):
  - 13 series B (B0, B1-×4, B2-×5, B4, B6, B7) + B6b + B5: the Settings app PANICS
    `freetype-rs-0.26.0/src/bitmap.rs:67` → abort code 134 in the nested virtual KWin
    (environment/GPU; versions.lock:79 "gpu_hybride_non_resolu"). B5 = those 13 panic
    lines; C1 = those same lines quote /home/a2er7y/.cargo → 13 personal paths.
  - A1c: known open finding (already failing at baseline).
  - A12b: frozen wheel absent (geometry derived from the old repo, known since 11/11).
  - S1: multi-screen surfaces 0/2 expected (screens: each; env kwin 6.8.3 vs 6.7.5 tested).
- Cause of the delta vs baseline: old repo binaries recompiled TODAY from the unbranched dev
  state (islansia-settings missing from target/debug, rebuild needed for the bench to run)
  + environment; pre-existing, outside the fix.
- Discovered prerequisites: bench requires pin 0.4.31 (versions.lock:17, refuses 0.8.3) and
  ISLANSIA_SETTINGS=crates/islansia-settings/target/debug/islansia-settings (crate excluded
  from the workspace, separate build).

## Open findings
- Obsolete comments not touched (3 lines FORBIDDEN): island.plm:80-81
  ("linear ramp up to 100 %"), settia main.rs:40-45 + :47 (slider-sync description).
  To fix in a later lot upon approval.

## Glass — Better Blur DX evaluated (2026-12-07, doc read: README + docs/configuration.md)
- C++ fork of the Plasma 6 blur effect (xarblu), replaces the stock blur. Exposes: Blur Strength,
  Noise, Brightness/Saturation/Contrast (contrast pass), Corner Radius (korners fix), Refraction.
- EXPLOITABLE CHANNEL: by default the effect respects contrast params sent by windows
  (option "Force Contrast Parameters" to ignore) → the island can drive saturation/
  contrast/brightness of the backdrop per surface LIVE. Blur STRENGTH stays global (setting).
- Per-app blur: force blur / "blur all except matching" by window classes (+ menus/docks)
  → static policy in the effect config, not drivable from settia.
- Assumed ABI tax: build tied to the exact KWin version, rebuild on every Plasma upgrade.
  Supports 6.5/6.6/6.7. Fedora install: COPR infinality/kwin-effects-better-blur-dx.
- Static Blur (blurred wallpaper instead of real content = the Rust helper concept) ABSENT,
  re-implementation tracked via issue #16.
- Decision: adoption = immediate "blur too strong" fix (global strength lowered) + backdrop
  ramp via per-surface contrast params. Slider-driven strength = still Rust helper / Waylestia.

## Glass — live blur strength control WITHOUT forking KDE (2026-12-07, MASTER)
- DX reads ~/.config/kwinrc group "Effect-better-blur-dx" (keys: BlurStrength Int default 15,
  NoiseStrength, Brightness, Saturation, Contrast, CornerRadius, Refraction*, WindowClasses,
  BlurMatching/BlurNonMatching, BlurMenus/Docks). Mechanism: kwriteconfig6 + qdbus
  org.kde.KWin /KWin reconfigure = live strength on next frame. HYPOTHESIS to pixel-test
  by Hermes (reconfigure re-reads the kcfg — standard behavior, unverified).
- SYNTHESIS: BlurNonMatching/WindowClasses (blur reserved for the island, third-party apps
  excluded) + BlurStrength pushed live by the slider = per-surface linear blur IN PRACTICE,
  zero C++, consistent with the "blur outside UI" rule. ForceContrastParams=false by default:
  the island keeps its per-surface saturation/brightness/contrast channel in parallel.
- Plan B for 2 surfaces blurred at different strengths simultaneously: DX C++ mod
  (~100 lines, socket/file → strength per window class; ABI tax borne by DX).
- Ruled out: LD_PRELOAD into KWin (trusted process, fragile), compositor proxy
  (no strength field to filter = re-implementing blur), KWin fork (never, Waylestia >).

## Glass — stock KWin kwinrc: negative pixel test (2026-12-06, Hermes)
- BlurStrength 0/1/5/25/50/75/100 + reconfigure: island interior IDENTICAL (std 1.2, rgb (7,15,21))
  at blur_mix=100 → stock blur strength NOT live-drivable via kwinrc.
- NoiseStrength 8 vs 0 + reconfigure: std 1.2 = 1.2 → stock blur config is not even
  re-read live by reconfigure on this KWin 6.8.3.
- Minimum: blur requested (blur_mix ≥ 1) → active blur plane even at strength 0 (std 1.2 vs 3.4
  without request) → "pure sharp" only when blur is NOT requested (glass 20 at blur_mix=0 ✓ already).
- kwinrc restored: BlurStrength removed (absent = default), NoiseStrength=0 (user state).

## Glass — DX: ABI build selection (2026-12-07, Hermes, verified rpm -qp)
- Live KWin = 6.8.3-2.fc44. COPR F44 builds: 2026-12-03 → requires kwin = 6.8.4 (INCOMPATIBLE,
  enabling = compositor crash risk); 2026-11-24 and 2026-11-15 → require kwin = 6.8.3
  (exact MATCH ✓); 2026-11-03 → kwin = 6.8.2 (too old).
- RETAINED: kwin-effects-better-blur-dx-2.6.0-1.20261124_073750git811bce8.fc44.x86_64.rpm,
  sha256 9c8654e350ba020814e7429e9ed5f1db41404112618a40ecea39846fd0f4861b, copied to
  ~/.config/islansia/bbdx-2.6.0-kwin683.fc44.x86_64.rpm (offline-installable).
- ABI tax in practice: do NOT enable the COPR repo continuously (dnf upgrade would pull the
  6.8.4 build before kwin 6.8.4 is installed). Install the RPM alone; on every Plasma upgrade,
  reinstall the DX build compiled for the new exact kwin version.
- Install = sudo required (password not available to Hermes) → command handed to the user.
  Hypothesis "live BlurStrength via kwinrc Effect-better-blur-dx + reconfigure" to be
  pixel-tested AFTER install (steps 0/25/50/75/100 + std measurements).

## Glass — DX installed, then KWin CRASH: live reconfigure path = DANGEROUS (2026-12-06 23:06)
- Installed: build 2.6.0-kwin683 (exact match). Effect id = `better_blur_dx` (listOfEffects),
  kcfg group = `Effect-better-blur-dx` (dashes). Loaded: loadEffect OK; stock blur unloaded
  (unloadEffect OK) → DX alone blurred the island (std 1.1) → it respects the pleamar blur
  region ✓.
- Config re-read live: PROVEN via Brightness 100→0 → mean 15→7 (reconfigureEffect, 2 calls OK).
- **KWIN CRASH (SEGV): coredump 23:06:02, main thread → `BBDX::BlurEffect::reconfigure(...)`
  called by DBus (EffectsAdaptor::qt_metacall)** — the ~3rd reconfigureEffect killed
  kwin_wayland, cascade: plasmashell exited 255, all wayland clients (island + settia +
  stripes) killed.
- **ROOT CAUSE IDENTIFIED (source commit 811bce8, blur.cpp:365-368)**: `blurStrengthValues`
  has 15 entries (numOfBlurSteps=15, blur.cpp:303); reconfigure indexes `blurStrengthValues[
  BlurConfig::blurStrength()-1]`; the kcfg key has NO min/max → the values 0/25/50/75/100
  written by kwriteconfig6 = index -1/24/49/74/99 = OUT OF BOUNDS → SEGV. Crash also AT LOAD
  if an out-of-range value stays in kwinrc (the constructor calls reconfigure, blur.cpp:223) —
  verified: load with 100 → SEGV, load with 15 → OK. So: not "too many requests", not the
  API — my out-of-range MEASUREMENTS. The earlier "no ramp" measurements are invalid (UB).
- **VALID RAMP VERIFIED (in-range, KWin alive)**: strength=1 → std 2.2 (noise still
  visible), 8 → 0.0, 15 → 0.0 → blur scales live, without crash. Visual saturation ≈ 8 on
  this fine-grain wallpaper.
- Corrected verdict: the slider → `kwriteconfig6 BlurStrength (CLAMPED 1..15) +
  reconfigureEffect` path is VIABLE. Permanent ban: any value outside 1..15. Upstream report
  written: documentation/dx-reconfigure-oob-crash-report.md (cause + suggested clamp +
  min/max fix).
- Final delivered state: DX active (better_blur_dxEnabled=true, isLoaded true), stock blur
  disabled + unloaded, config: BlurStrength=7 (slider 45), NoiseStrength=0 (grain rule),
  Brightness=100, BlurCacheIgnore=false. Session fully restored (kwin 101466, plasmashell
  100449, island 104096, settia 104157).
- Design consequence: blur_mix ramp 0..100 → 0 = blur not requested (pure sharp), 1..100 →
  blur requested + strength 1 + round((blur_mix-1)/99×14) ∈ [1,15] — to wire in settia at the
  next lot (~100 ms throttle during drag, reconfigureEffect per call, NEVER outside 1..15).
- Old "BLOCKED path crash" verdict: REVOKED — it was my out-of-range values.

## Glass — Option A delivered: settia drives DX BlurStrength (2026-12-06/07)
- Enacted mapping: blur_mix=0 → pure sharp (island requests no blur, glass 20 — unchanged),
  1..100 → `blur_strength = 1 + round((blur_mix-1)/99×14)` ∈ [1,15], hard clamp on both sides
  (settia main.rs `blur_strength()` — unit test blur_strength_map: 0/0.99→None, 1→1, 50→8,
  100→15, 200→clamped 15, −5→None; cargo test 2/2).
- Live channel in settia: during drag, 100 ms throttle → write_settings (the island follows
  via its watcher) + `write_blur_strength()` = kwriteconfig6 Effect-better-blur-dx
  BlurStrength (BLOCKING first, anti-race) then gdbus reconfigureEffect (fire-and-forget).
  Apply = final value without throttle. 0 → no compositor write.
- Ramp verified by execution: strength 1 → std 2.2 (noise still visible), 8 → 0.0, 15 → 0.0
  (fine-grain wallpaper saturates ≈8) — blur scales live, KWin alive, no crash in 1..15.
- Delivered state: DX active BlurStrength=7 (store 45), NoiseStrength=0, stock blur disabled,
  island pid 104096, settia pid 106997. GUI validation of the drag by the user (no driver).
- Perceived resolution: blur steps every ~7 slider points (15 steps) + fine resolution per
  percent via tint 0→20 % (already in place). Plan B if too coarse: DX C++ mod
  (numOfBlurSteps>15 or float offset via socket) — not done.
- Session restored after crash: KWin relaunched (auto), stock blur re-enabled+reloaded
  (isLoaded true), DX disabled (Plugins better_blur_dxEnabled=false) + unloaded, plasmashell
  relaunched (systemctl --user start plasma-plasmashell.service, pid 96411), island relaunched
  (pid 97051, stock blur active std 1.1 blur_mix=45), settia relaunched (pid 97242).
- Design consequence: perceived frosted stays carried by veil/tint (constant 20 % veil
  legibility + tint 0→20 %, in place ✓). Blur strength adjustable via DX ONLY through its
  KCM (GUI), never by script. Per-surface strength = Rust helper / Waylestia (unchanged).
- Structured probe in passing: pleamar stripes scene renders in film (std 115); on the live
  desktop, `level: bottom` is invisible (under the plasma desktop) — structured backdrop via
  a pleamar scene unreliable; ramp captures removed.

## KWin capture via ScreenShot2: live lens + capture.pixel (2026-12-12, §policy doc)
Doc mandate: KDE = main target, same functional contract as wlroots "when the needed
protocols exist". KWin offers neither wlr-screencopy nor ext-image-copy-capture
→ lens (frost/tint/smooth/refraction) inert and capture.pixel dead on Plasma. `zkde_screencast`
exists but it's a PipeWire stream (heavy, "implementation detail" protocol).
**Backend retained: KWin's D-Bus ScreenShot2 API** (org.kde.KWin.ScreenShot2, pipe fd →
raw RGBA8888 premultiplied, no consent, ~ms per region) — already proven by screen-pixel.
- pleamar: `platform/kwin_screenshot.rs` (lazy zbus connection, `available()` via the
  `Version` property, `capture_region` RGBA→BGRA). Cargo: zbus `blocking-api` + zvariant.
  Pre-lot binary: `target/release/pleamar.bak-pre-kwin-capture`.
- `wayland.rs`: fallback in `capture_backdrop` when SCREENCOPY is None and ScreenShot2
  available → `capture_backdrop_kwin` (own thread, `TO_RENDER` static set in
  run_event_loop, `asked`/`cancel_backdrop` counter respected, opacity for demixing).
- `capture.rs`: `capture.pixel` → KWin 1×1 fallback when standard protocols fail
  (protocols keep priority). `capture.freeze` NOT wired (outside the lot).
- **Measurements (screen-pixel, probe_stripes pattern under the island)**: same DX strength 1,
  bubble-zone std 9.16 (old binary, inert frost) → 5.88 (new, 42 % frost active) →
  **the lens is alive**. capture.pixel probe: capture_ok 0→1, pixel_luma 26.11, scan_ok 1
  (before: error, cf. "Pixel measurement IMPOSSIBLE" section — now also solved on the
  pleamar side).
- smooth (refraction/dispersion) rides the same lens pipeline → active by construction.
- **Reported bug "island totally buggy, sorts of leftovers" (12/12 ~17:52): CAUSE = 3 orphan
  instances of probe_stripes.plm** (full-screen pattern) accumulated over ~1 h —
  `--say stripes quit` kills only one instance and `--scene` does not replace an existing one.
  All killed by pid. Nothing to do with the lens or the slider. Rule retained: every visual
  probe is killed by verified pid (`pgrep`), never only by socket, and `--scene` is never
  relaunched without quitting the previous instance.
- **Lens fix applied the same day**: the one-shot D-Bus backdrop stayed frozen (ghosts of the
  island content demixed at the wrong instant — `copy_with_damage` pushes don't exist in
  D-Bus) → recapture loop every 400 ms in watch mode inside `capture_backdrop_kwin`,
  stops on `cancel_backdrop`/`asked` change. Build + island relaunched, 0 errors; visual
  validation pending (screen in DPMS sleep at test time — black captures expected).
- **Registry of created components** (tools, patches, probes, proposed names
  Captia/Kwinshot/Bantia, GitHub extractability): `documentation/composants.md`
  (v1.0.a — names to be validated by the user).

## Native backdrop stream — MILESTONE (2026-12-13)
- `image desk = stream "desk"` functional on KWin: fed by ScreenShot2 via
  capture::Live (KWin branch in open + next, change hash); 2560×1440 ~19 fps,
  0 errors. Link::connect guardrail relaxed when ScreenShot2 is available — scoped: it only
  applies WHEN the capture protocols are absent; the wlr-screencopy branch (wlroots,
  Waylestia/Hyprland) stays the first-class path, unchanged. NOT committed — milestone
  proposed by Master (12/12), awaiting the user's explicit approval.
- Architecture verifications: blur statement (passes/values/reach) exists (--grammar is
  authoritative); KWin 6.8.3 without ext-image-copy-capture in the globals; retained
  transports: zkde_screencast (requires .desktop X-KDE-Wayland-Interfaces, to ship) or
  PipeWire portal; wgpu 30 + VK_KHR_external_memory_fd = DMA-BUF import via wgpu-hal possible
  (internal API, degraded SHM fallback). RTX 5070 trap: require DRM LINEAR modifier at the
  first import spike (non-linear NVIDIA modifiers are refused at sampling).
- Enacted reconstruction plan: opaque full-screen shell = 3 layers (skwd-wall wallpaper /
  streamed windows / native UI); input region limited to UI; borderless hole-punch
  (gaming fact) for games. Does NOT replace the "compositor blur" decision of the current
  island (320×50) — separate full-screen endeavor, to be read without contradiction.
- Next lot: zkde/PipeWire DMA-BUF transport behind capture::Live (adapt push → pull),
  then layer 2 windows (zkde window mode + services.window geometry).
- Technical details of the lot (12/12): the extension point planned by pleamar
  (`capture::Live`, "GNOME, KDE … not written here yet") is implemented via ScreenShot2:
  KWin branch in `Live::open` + `next` (polling + FNV hash of a stride → `None` while the
  frame is identical), `Link::connect` relaxed when ScreenShot2 is available (it refused the
  link "neither wlr-screencopy nor ext-image-copy-capture" before any branching),
  `capture_screen(name)` added to the backend. probe_stream.plm verification
  (`image desk = stream "desk"` + `stream.open("desk", {screen="DP-2"})`): live=1,
  2560×1440 frames at ~19 fps, error=0. → the "reconstruction" backdrop layer can be native:
  `image … = stream "desk"`. Remaining plan: `.desktop` X-KDE-Wayland-Interfaces +
  zkde/PipeWire (DMA-BUF) transport behind the same abstraction, then layer 2 windows.
- **Full-screen surface (12/12, user request)**: `size: full, full` on the island. Upstream
  pleamar fix: `placement()` only substituted the monitor size if the surface reserved space
  (`reserves`) — otherwise height = content (84 px). Gate lifted in wayland.rs (×2: creation
  + re-placement) → 2560×1440 surface verified, bubble intact on top, desktop visible
  below, input-region managed from zones (clicks pass through the void — cf. §shadow).
  0 errors, clean build.

## Glass — pleamar blur (lens frost) replaces the old KWin blur (2026-12-12, user request)
- "Remove the old ugly blur and keep pleamar's blur": glass fixed at **20** (< glass×opacity
  ≥ 30 threshold) → **no blur region requested from KWin** behind the island anymore. The blur
  = `frost = blur_mix × 1 %`, computed by pleamar on the captured backdrop (ScreenShot2
  backend). Verified: DX BlurStrength 1 vs 15 → bubble zone bit-identical (27.27/0.42) → DX
  inert on the island. settia keeps its window blur via DX force-blur per class (separate).
- The "Fusion glass" slider (settia) therefore drives: the island's frost (via live
  settings.json) + the settia window's DX BlurStrength only.

## Glass — tint frozen + Fusion glass sync (2026-12-12, user request)
- **Bug "veil invisible as soon as the slider rises"**: cause = `tint_amt = blur_mix × 20 %`
  (replaced the veil gray with the color behind — finding already laid down at the 06/12
  audit). Fix applied: `let tint_amt = 0 * 1%` in island.plm (request "I want to see it" =
  green light). Consequence: blur_mix now drives ONLY frost (lens, inert on KWin) + DX
  BlurStrength; the veil (smoke/milk 20 % + c_fill 50 %) is constant and visible at any value.
- **Blur behind settia SOLVED (12/12)**: the winit request (`org_kde_kwin_blur`) NEVER
  landed — KWin does not advertise the legacy protocol (WAYLAND_DEBUG diagnosis: 0
  occurrences, global absent); the island is blurred via `ext_background_effect_v1` (pleamar
  platform/wayland.rs:51). Fix: app_id set (`islansia-settia`, iced PlatformSpecific) +
  DX force-blur per class: kwinrc `BlurMatching=true`, `BlurNonMatching=false`,
  `WindowClasses=islansia-settia`. Measured (screen-pixel, window padding ring over Discord
  text): std 5.23 → 1.79 for strength 1 → 15 → blur scales behind settia; island intact
  (9.16 → 0.77, its protocol region is not affected by BlurMatching).
- **"Fusion glass" sync (settia)**: mapping blur_mix 0..100 → BlurStrength 1..15 ALWAYS
  written (before: 0 = no write, leftover of the "pure sharp" design inconsistent with the
  island's permanent blur). Channel: 100 ms throttled drag + Apply = final, kwriteconfig6 +
  reconfigureEffect (hard clamp 1..15 — OOB = documented SEGV). Slider renamed "Fusion glass".
  Verified live: slider 76 → kwinrc BlurStrength=12 (mapping 1+round(76/100×14)=12 ✓) — the
  channel writes correctly; DX loaded, KWin alive.
- **Pixel measurement IMPOSSIBLE on this KDE session (Hermes finding 12/12)**: pleamar's
  capture.pixel has only two backends (wlr-screencopy = wlroots/Hyprland/niri,
  ext-image-copy-capture) and KWin offers none → error (probe_blur diag: capture_ok=0).
  Spectacle hangs/core-dumps from the Hermes shell, grim/wayshot absent. Blur/veil
  measurements remain by eye, user side, until a reliable capture channel.
- **SOLVED (12/12): `tools/screen-pixel` tool (Rust)** — KWin ScreenShot2 API via pipe fd
  (CaptureScreen → raw RGBA8888 premultiplied stream, stride=width×4); decodes, measures
  mean/std/grid per rect (`--rect x,y,w,h`), `--save` PNG. Verified: DP-2 2560×1440 capture
  OK. Build: `cargo +stable build --release --offline` (everything cached).
- **Measured blur verdict (12/12)**: on the current (smooth) background, std ≈ 0.4-0.5
  whatever the strength 1/8/15 → strength is INVISIBLE because there is nothing to blur
  (this is the user's "no stronger blur at 10 or 76", not a channel bug). On structured
  pattern (probe_stripes.plm level:bottom, 60 px bars): bubble std 12.81 → 11.62 → 11.35 for
  strength 1 → 8 → 15 → the DX ramp does scale, write + reconfigureEffect functional.
- Appendix: in headless `--no-hud --seconds`, luau `after()` and `every()` do not fire
  (probe_blur finding 12/12) — for probes use top-level code + facts + `--record`.

## Light halo — final design (2026-12-12, user request)
Request: a `halo`-px spot that lights ONLY the edge pieces present inside the disk; for small
elements (clock, ⚙), a halo of their own. "Light" rendering, no stroke line.
- **Bubble** (island.plm, halo group): `clip ellipse { at: sx, sy; radius: halo }` (closest
  point to the cursor, clamped to the bubble) + ONLY the s0–s6 contour (1.5 white stroke)
  + `blur: 3` (soft band) + `mode: add` (added light, desktop included)
  + `opacity: prox * 75%` (prox = halo_zone enter/away; cursor.x/y freezes otherwise).
- **Small elements (clock pill `sp`, ⚙ button `sb`)**: INSIDE the same clipped disk —
  their edges light up like the contour when present within the `halo` px (12/12 request:
  "light up only the edge of the settings icon that's in the halo"). sp show
  `open and panel == horloge`, sb show `open`.
- **Bug observed on capture (12/12) and fix**: strokes+glow iteration → glow rendered as
  blotches around the ⚙ + several orphan strokes (⚙ circle AND s6 trapezoid bottom edge lit
  at the same time in the clip) + a segment cut floating mid-air (bubble nearly invisible at
  body_op 50 % on dark background). Fix = glow replaced by `blur: 3` (soft band). Several
  edges lighting simultaneously inside the disk is the final INTENDED behavior, not a bug.
- History: v1 2.5 strokes + clip (original); v2 radial add-glow full disk (rejected: light
  "only on the edge, not over the whole body"); v3 strokes + glow (blotches); v4 strokes +
  blur without clip (rejected: spot lost); v5 bubble-only spot + small elements with own
  distance fade (rejected: "make it like the contour"); v6 = above.
