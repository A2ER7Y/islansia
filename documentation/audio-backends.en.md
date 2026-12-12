# Islansia audio backends — implementation contract (v1.0.a)

Agent document (R2: born as `.a`, never promoted by the agent). Functional source:
`documentation/architecture-pleamar.md` (§6.5 Player mode, §7.1 audio controls,
§13.3 MPRIS, §13.4 Audio/PipeWire/CAVA, §14.1/§14.4/§14.5/§14.8). Runtime reference:
**pleamar 0.8.3 · language 0.15** (`~/Téléchargements/Islansia-amont/pleamar/target/release/pleamar`,
the one used by `launch.sh`). The pleamar on PATH (`~/.local/bin`) is a **different 0.7.31** — do not use it for tests.

## Baseline verification (2026-12-06, Hermes, probe `shell/probe_audio.plm`)

`--check` ok under 0.7.31 AND 0.8.3. 8–12 s runs on the live session (KWin wayland-1,
PipeWire active, MPRIS player = chromium/localtify). Evidence:
`~/.hermes/cache/scratch/probe_audio.tsv`, `probe_play.tsv` (0.7.31), `probe_play083.tsv` (0.8.3).

AS-RUN findings, common to both builds:

- `media` fills: `player`, `title`, `artist`, `album`, `length`, `playing`,
  `position`. Native selection policy per §14.4 (risk #14): the reported player =
  the one playing, else the last one that played (verified: chromium reported while
  paused). `players` = full list by bus name.
- **`position` is a snapshot: frozen for the whole playback** (65 measurement lines
  over ~10 s, identical position, `playing=1`, `audio.level` oscillating).
  → Risk #6 **confirmed on the pleamar baseline**: local-clock extrapolation
  + soft resync is mandatory (spec §6.5 already plans it; it is no longer a
  hypothesis but a measured constraint).
- `audio` fills: `volume` (0–1), `muted`, `outputs`/`inputs`, `apps` (one record
  per stream: volume/muted/playing — baseline of the per-app mixer, risk #70).
- `audio.level` oscillates 0↔0.01 during playback, 0 at silence: instant VU
  (≤30/s), **not** a 16-band spectrum.
- Permission: `services: "media"` = listen-only; commands (`media.toggle`,
  `next`, `previous`, `seek`, `step`, `media.choose`) behind `"media.*"`,
  `audio.default` behind `"audio.*"` ("listening is not commanding" rule).

## Backend inventory

| # | Backend | Implementation | State | Design notes |
|---|---|---|---|---|
| B1 | Player (metadata, controls, player choice) | **native pleamar** `service media` | **wired L1 (07/12): title + progress + ⏮⏵/⏸⏭ in island.plm, verified by execution** | Clock-extrapolated position + resync to reports (measured constraint #6): 500 ms tick × rate in luau, `sys.watch("media")`, rebase on pause/seek/new track — evidence: pos_disp 129.05→135.05 over 6 s of exact playback, rebase pause 135.49, toggle via event ×2. Luau limit: `on change` does not accept text fields (track rebase on the watch side). Player choice (`media.choose`) not wired. |
| B2 | Mixer / inputs / outputs | **native pleamar** `service audio` | baseline verified | Volume cap 1.0 by default, 1.5 boost on explicit action only (risk #63). UI generated from capabilities — no ghost setting. |
| B3 | VU meter | **native pleamar** `service audio.level` | baseline verified | Use: simple indicator / fallback. Does not replace the spectrum. |
| B4 | 16-band spectrum (CAVA) | **Rust bridge** (§14.8) | to implement | CAVA in raw binary mono 16 bars, read by the bridge; heartbeat + bounded restart (risk #2); follows the default sink (risk #18); publishes to the Color Engine. No terminal output parsing. |
| B5 | Lyrics (LRCLIB) | **Rust service** (network + persistence, §20.4) | to implement | Regex cleanup of metadata (" - Topic", "(Official Video)"…); disk cache + failure cache with TTL (risk: re-requests); sync = extrapolation #6 + 2–3 s lerp; display only while playing; silent failure offline/429. |
| B6 | Skip macros | **Rust (persistence) + scene handler** | to implement | Artist+title+**source** key; multiple `from`/`to` segments; absolute `SetPosition` when `can_seek` (risk #16); applied on every natural track start, never after a manual seek into the segment; silent failure; shared handler for button + bind. |

Dependency: B4 publishes to the Color Engine (§5) — crate not yet created in V2.
B5/B6 are standalone Rust crates testable without UI (mock HTTP / temporary
files), per §20.5 (unit + fault injection).

## Risk → status table

| Risk | Contract mitigation | Status |
|---|---|---|
| #6 position not re-evaluated | clock extrapolation + seek resync | **measured, confirmed** (probe 0.7.31 + 0.8.3) |
| #12 trackid unreliable | identity by normalized metadata | retained (pleamar does not expose trackid) |
| #14 no global active player | native pleamar policy (playing > last played > first) | probe-verified |
| #16 relative seek ignored | absolute `media.seek`, post-seek check, no retry loop | to validate against a real player |
| #17 MPRIS volume absent | slider disabled if unsupported | to confirm per player |
| #2 CAVA without data | Rust bridge heartbeat, bounded restart, silence otherwise | by construction (B4) |
| #18 CAVA keeps old sink | bridge follows the default sink, restart on confirmed change | by construction (B4) |
| #63 volume >100 % distortion | 1.0 cap, 1.5 explicit boost | by construction (B2/UI) |
| #70 effects (EasyEffects…) in the graph | mixer groups by stream classes/properties | to design with `audio.apps` |
| #64 pw-dump parsing | source of truth = native services, no text parsing | respected (native pleamar) |

## Proposed lots (micro-lots, in order)

1. **L1 — Scene wiring**: declare `media` (+`media.*`) and `audio` (+`audio.*`)
   in `island.plm`, minimal player state (metadata + play/pause/next), luau clock
   extrapolation. Tests: `--check` + extended probe.
2. **L2 — Mixer**: input/output widget + per-app volume from `audio.apps`/`outputs`/`inputs`.
3. **L3 — `islansia-lyrics` crate**: LRCLIB + caches + regex (unit tests, mock HTTP).
4. **L4 — `islansia-skip` crate + handler**: rules, persistence, `media.seek`.
5. **L5 — CAVA bridge**: `services/islansia-cava` (raw, heartbeat, sink) — after the
   Color Engine baseline is created (dependency).
6. **L6 — lyrics in Player mode**: binding L3 to the scene.

## Definition of done (reminder §20.7)

Parameter documented and migrated; normal/empty/error/unavailable states; risks
linked; tests passed on the claimed target; Safe Mode bypasses; private data
covered; plan B with equal behavior or explicit engine limitation.
