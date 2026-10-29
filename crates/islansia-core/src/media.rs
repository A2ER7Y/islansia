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

    /// Après veille/reprise, l’horloge murale n’est jamais extrapolée : l’appelant
    /// fournit une position MPRIS fraîche.
    pub fn resume_from_suspend(
        &mut self,
        fresh_position_ms: u64,
        monotonic_ms: u64,
        playing: bool,
    ) {
        self.resync(fresh_position_ms, monotonic_ms, playing);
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
}
