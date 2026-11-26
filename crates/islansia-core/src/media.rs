use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackMetadata {
    pub artist: String,
    pub title: String,
    pub album: Option<String>,
    pub source: String,
    pub track_id: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TrackKey {
    pub artist: String,
    pub title: String,
    pub source: String,
}

impl TrackMetadata {
    pub fn key(&self) -> TrackKey {
        TrackKey {
            artist: normalize_metadata(&self.artist),
            title: normalize_metadata(&self.title),
            source: self.source.trim().to_ascii_lowercase(),
        }
    }

    pub fn lyrics_cache_key(&self) -> String {
        let key = self.key();
        format!(
            "{}|{}|{}|{}|{}",
            key.artist,
            key.title,
            key.source,
            self.track_id.as_deref().unwrap_or("no-track-id"),
            self.duration_ms
                .map(|duration| duration.to_string())
                .unwrap_or_else(|| "no-duration".to_owned())
        )
    }
}

/// Nettoyage limité aux suffixes promotionnels courants. Les mentions live,
/// remix et radio edit sont conservées pour ne pas fusionner deux versions.
pub fn normalize_metadata(input: &str) -> String {
    let mut value = input.trim().to_ascii_lowercase();
    for suffix in [
        " - topic",
        "(official video)",
        "[official video]",
        "(official audio)",
        "[official audio]",
        "(lyric video)",
        "(lyrics video)",
    ] {
        if value.ends_with(suffix) {
            value.truncate(value.len() - suffix.len());
            value = value.trim_end().to_owned();
        }
    }
    value
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || character.is_whitespace() {
                character
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkipSegment {
    pub from_ms: u64,
    pub to_ms: u64,
}

impl SkipSegment {
    pub fn validate(self) -> Result<Self> {
        if self.from_ms >= self.to_ms {
            return Err(IslansiaError::InvalidConfig(
                "segment de skip vide ou inversé".to_owned(),
            ));
        }
        Ok(self)
    }

    fn contains(self, position_ms: u64) -> bool {
        position_ms >= self.from_ms && position_ms < self.to_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkipRule {
    pub track: TrackKey,
    pub segments: Vec<SkipSegment>,
    pub enabled: bool,
}

impl SkipRule {
    pub fn validate(&self) -> Result<()> {
        if self.track.artist.is_empty()
            || self.track.title.is_empty()
            || self.track.source.is_empty()
        {
            return Err(IslansiaError::InvalidConfig(
                "clé de skip incomplète".to_owned(),
            ));
        }
        let mut previous_to = 0;
        for segment in &self.segments {
            segment.validate()?;
            if segment.from_ms < previous_to {
                return Err(IslansiaError::InvalidConfig(
                    "segments de skip qui se chevauchent".to_owned(),
                ));
            }
            previous_to = segment.to_ms;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackObservation {
    NaturalStart { position_ms: u64 },
    Position { position_ms: u64 },
    ManualSeek { position_ms: u64 },
}

/// Un seek manuel ne re-skippe jamais. Les autres observations appliquent les
/// segments de la piste courante, y compris après un next manuel (NaturalStart).
pub fn skip_target(rule: &SkipRule, observation: PlaybackObservation) -> Option<u64> {
    if !rule.enabled {
        return None;
    }
    match observation {
        PlaybackObservation::ManualSeek { .. } => None,
        PlaybackObservation::NaturalStart { position_ms }
        | PlaybackObservation::Position { position_ms } => rule
            .segments
            .iter()
            .find(|segment| segment.contains(position_ms))
            .map(|segment| segment.to_ms),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCapabilities {
    pub bus_identity: String,
    pub track_id: Option<String>,
    pub can_control: bool,
    pub can_seek: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekRequest {
    pub expected_bus_identity: String,
    pub expected_track_id: String,
    pub position_ms: u64,
}

/// Décision atomique côté modèle : l’appel D-Bus doit revérifier l’identité
/// juste avant `SetPosition(TrackId, position)`.
pub fn validate_seek(player: &PlayerCapabilities, request: &SeekRequest) -> Result<()> {
    if !player.can_control || !player.can_seek {
        return Err(IslansiaError::Unsupported {
            compositor: "mpris",
            capability: "seek_non_supporte".to_owned(),
        });
    }
    if player.bus_identity != request.expected_bus_identity
        || player.track_id.as_deref() != Some(request.expected_track_id.as_str())
    {
        return Err(IslansiaError::Conflict(
            "lecteur ou piste modifié pendant le scrub".to_owned(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionEstimator {
    base_position_ms: u64,
    base_monotonic_ms: u64,
    playing: bool,
    duration_ms: Option<u64>,
}

/// Marge au-delà de la durée dans laquelle une position MPRIS reste
/// crédible (lecteurs imprécis près de la fin) ; au-delà, la donnée est
/// jugée aberrante. Même politique que la garde Luau de island.luau
/// (P2-6, passe 38 : `POSITION_MARGIN_S = 5`).
pub const POSITION_TOLERANCE_MS: u64 = 5_000;

/// Une observation MPRIS au-delà de durée + marge est aberrante : l'appelant
/// la refuse et CONSERVE son estimation courante (la barre ne saute pas).
/// Sans durée connue, toute position est crédible (`u64` exclut déjà le
/// négatif et le NaN). Garde P2-6 — miroir de `plausible()` côté Luau.
pub fn is_plausible(position_ms: u64, duration_ms: Option<u64>) -> bool {
    match duration_ms {
        Some(duration) => position_ms <= duration.saturating_add(POSITION_TOLERANCE_MS),
        None => true,
    }
}

impl PositionEstimator {
    pub fn new(
        position_ms: u64,
        monotonic_ms: u64,
        playing: bool,
        duration_ms: Option<u64>,
    ) -> Self {
        Self {
            base_position_ms: position_ms,
            base_monotonic_ms: monotonic_ms,
            playing,
            duration_ms,
        }
    }

    pub fn position(&self, monotonic_ms: u64) -> u64 {
        let elapsed = if self.playing {
            monotonic_ms.saturating_sub(self.base_monotonic_ms)
        } else {
            0
        };
        let position = self.base_position_ms.saturating_add(elapsed);
        self.duration_ms
            .map(|duration| position.min(duration))
            .unwrap_or(position)
    }

    pub fn resync(&mut self, position_ms: u64, monotonic_ms: u64, playing: bool) {
        self.base_position_ms = position_ms;
        self.base_monotonic_ms = monotonic_ms;
        self.playing = playing;
    }

    /// Re-ancrage défendu (garde P2-6) : une observation aberrante (au-delà
    /// de durée + marge) est REFUSÉE et l'estimation courante conservée —
    /// retourne `true` si l'observation a été acceptée. Le ré-ancrage brut
    /// reste disponible via `resync` pour un appelant qui a déjà validé.
    pub fn resync_checked(&mut self, position_ms: u64, monotonic_ms: u64, playing: bool) -> bool {
        if !is_plausible(position_ms, self.duration_ms) {
            return false;
        }
        self.resync(position_ms, monotonic_ms, playing);
        true
    }

    /// Changement de durée SEUL (ré-édition des métadonnées, stream dont la
    /// durée se précise) : la base d'extrapolation n'est PAS réinitialisée —
    /// seule la borne change (garde P2-6). Un vrai changement de piste passe
    /// par `resync_checked` avec la position fraîche de la nouvelle piste.
    pub fn set_duration(&mut self, duration_ms: Option<u64>) {
        self.duration_ms = duration_ms;
    }

    /// Après veille/reprise, l'horloge murale n'est jamais extrapolée : l'appelant
    /// fournit une position MPRIS fraîche (re-lue au réveil — mpris.rs:186 côté
    /// amont) ; une position fraîche ABERRANTE est refusée (garde P2-6) et
    /// l'estimation d'avant la veille conservée — retourne `true` si acceptée.
    pub fn resume_from_suspend(
        &mut self,
        fresh_position_ms: u64,
        monotonic_ms: u64,
        playing: bool,
    ) -> bool {
        self.resync_checked(fresh_position_ms, monotonic_ms, playing)
    }

    pub fn needs_recalibration(&self, monotonic_ms: u64, interval_ms: u64) -> bool {
        monotonic_ms.saturating_sub(self.base_monotonic_ms) >= interval_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlayerActivity {
    bus_identity: String,
    playing: bool,
    sequence: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ActivePlayerSelector {
    players: Vec<PlayerActivity>,
    sequence: u64,
}

impl ActivePlayerSelector {
    pub fn update(&mut self, bus_identity: &str, playing: bool) {
        self.sequence += 1;
        let activity = PlayerActivity {
            bus_identity: bus_identity.to_owned(),
            playing,
            sequence: self.sequence,
        };
        if let Some(existing) = self
            .players
            .iter_mut()
            .find(|player| player.bus_identity == bus_identity)
        {
            *existing = activity;
        } else {
            self.players.push(activity);
        }
    }

    pub fn remove(&mut self, bus_identity: &str) {
        self.players
            .retain(|player| player.bus_identity != bus_identity);
    }

    pub fn active(&self) -> Option<&str> {
        self.players
            .iter()
            .filter(|player| player.playing)
            .max_by(|a, b| {
                a.sequence
                    .cmp(&b.sequence)
                    .then_with(|| b.bus_identity.cmp(&a.bus_identity))
            })
            .or_else(|| {
                self.players.iter().max_by(|a, b| {
                    a.sequence
                        .cmp(&b.sequence)
                        .then_with(|| b.bus_identity.cmp(&a.bus_identity))
                })
            })
            .map(|player| player.bus_identity.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata() -> TrackMetadata {
        TrackMetadata {
            artist: "Artist - Topic".to_owned(),
            title: "Song (Official Video)".to_owned(),
            album: None,
            source: "Spotify".to_owned(),
            track_id: Some("track-a".to_owned()),
            duration_ms: Some(200_000),
        }
    }

    #[test]
    fn cle_inclut_source_et_cache_inclut_piste_et_duree() {
        let key = metadata().key();
        assert_eq!(key.artist, "artist");
        assert_eq!(key.title, "song");
        assert_eq!(key.source, "spotify");
        assert!(metadata().lyrics_cache_key().contains("track-a"));
        let mut other_source = metadata();
        other_source.source = "YouTube Music".to_owned();
        assert_ne!(key, other_source.key());
    }

    #[test]
    fn remix_et_live_ne_sont_pas_fusionnes() {
        assert_ne!(
            normalize_metadata("Song (Live)"),
            normalize_metadata("Song (Studio)")
        );
    }

    #[test]
    fn skip_intro_outro_et_exception_seek_manuel() {
        let rule = SkipRule {
            track: metadata().key(),
            segments: vec![
                SkipSegment {
                    from_ms: 0,
                    to_ms: 12_000,
                },
                SkipSegment {
                    from_ms: 180_000,
                    to_ms: 195_000,
                },
            ],
            enabled: true,
        };
        rule.validate().unwrap();
        assert_eq!(
            skip_target(&rule, PlaybackObservation::NaturalStart { position_ms: 0 }),
            Some(12_000)
        );
        assert_eq!(
            skip_target(
                &rule,
                PlaybackObservation::Position {
                    position_ms: 181_000
                }
            ),
            Some(195_000)
        );
        assert_eq!(
            skip_target(
                &rule,
                PlaybackObservation::ManualSeek { position_ms: 5_000 }
            ),
            None
        );
    }

    #[test]
    fn set_position_exige_meme_piste_et_seek_possible() {
        let player = PlayerCapabilities {
            bus_identity: "bus-a".to_owned(),
            track_id: Some("track-a".to_owned()),
            can_control: true,
            can_seek: true,
        };
        let request = SeekRequest {
            expected_bus_identity: "bus-a".to_owned(),
            expected_track_id: "track-a".to_owned(),
            position_ms: 42_000,
        };
        validate_seek(&player, &request).unwrap();
        let mut changed = player.clone();
        changed.track_id = Some("track-b".to_owned());
        assert!(validate_seek(&changed, &request).is_err());
        let mut no_seek = player;
        no_seek.can_seek = false;
        assert!(validate_seek(&no_seek, &request).is_err());
    }

    #[test]
    fn extrapolation_bornee_et_recalage_apres_veille() {
        let mut estimator = PositionEstimator::new(10_000, 100, true, Some(60_000));
        assert_eq!(estimator.position(1_100), 11_000);
        estimator.resync(20_000, 2_000, false);
        assert_eq!(estimator.position(9_000), 20_000);
        estimator.resume_from_suspend(21_000, 100_000, true);
        assert_eq!(estimator.position(101_000), 22_000);
        assert!(estimator.needs_recalibration(104_500, 2_500));
    }

    #[test]
    fn dernier_player_en_lecture_gagne_et_disparition_vide_etat() {
        let mut selector = ActivePlayerSelector::default();
        selector.update("player-a", true);
        selector.update("player-b", true);
        assert_eq!(selector.active(), Some("player-b"));
        selector.update("player-b", false);
        assert_eq!(selector.active(), Some("player-a"));
        selector.remove("player-a");
        assert_eq!(selector.active(), Some("player-b"));
        selector.remove("player-b");
        assert_eq!(selector.active(), None);
    }

    // ---- Gardes P2-6 (passe 38) — miroir des scénarios du harnais
    // scripts/test_mpris_gardes.sh ----

    #[test]
    fn position_aberrante_refusee_et_ancre_conservee() {
        let mut estimator = PositionEstimator::new(40_000, 1_000, false, Some(200_000));
        // Au-delà de durée + marge : refusée, l'estimation ne bouge pas (G1b).
        assert!(!estimator.resync_checked(999_999_000, 2_000, true));
        assert_eq!(estimator.position(3_000), 40_000);
        // Dans la durée : acceptée (G1e).
        assert!(estimator.resync_checked(50_000, 2_000, true));
        assert_eq!(estimator.position(3_000), 51_000);
        // Borne exacte de la marge : durée + 5 000 ms inclus, au-delà refusé.
        assert!(is_plausible(205_000, Some(200_000)));
        assert!(!is_plausible(205_001, Some(200_000)));
        // Sans durée connue, toute position est crédible.
        assert!(is_plausible(u64::MAX, None));
    }

    #[test]
    fn changement_de_duree_seul_ne_reinitialise_pas() {
        let mut estimator = PositionEstimator::new(40_000, 0, true, Some(60_000));
        // Longueur seule 60 s → 200 s : la base est conservée (G3).
        estimator.set_duration(Some(200_000));
        assert_eq!(estimator.position(1_000), 41_000);
        // La nouvelle borne s'applique à l'extrapolation (G2 plafond).
        estimator.set_duration(Some(45_000));
        assert_eq!(estimator.position(10_000), 45_000);
    }

    #[test]
    fn extrapolation_plafonnee_a_la_duree_et_pas_en_pause() {
        // Borne haute : jamais au-delà de la durée.
        let estimator = PositionEstimator::new(59_000, 0, true, Some(60_000));
        assert_eq!(estimator.position(60_000), 60_000);
        // En pause, l'horloge n'extrapole plus (G2b : immobilité exacte).
        let paused = PositionEstimator::new(40_000, 0, false, Some(200_000));
        assert_eq!(paused.position(150_000), 40_000);
    }

    #[test]
    fn reprise_sur_position_fraiche_aberrante_refusee() {
        let mut estimator = PositionEstimator::new(40_000, 0, false, Some(200_000));
        // Position « fraîche » aberrante au réveil : refusée, l'estimation
        // d'avant la veille est conservée (garde 4).
        assert!(!estimator.resume_from_suspend(999_999_000, 5_000, true));
        assert_eq!(estimator.position(5_100), 40_000);
        // Vérité fraîche crédible : acceptée et re-ancrée (G6).
        assert!(estimator.resume_from_suspend(75_000, 5_000, true));
        assert_eq!(estimator.position(5_100), 75_100);
    }
}
