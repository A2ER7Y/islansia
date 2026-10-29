use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LrcLine {
    pub timestamp_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lyrics {
    Synced(Vec<LrcLine>),
    Unsynced(String),
    Instrumental,
    NotFound,
}

pub fn parse_lrc(input: &str) -> Result<Lyrics> {
    let mut synced = Vec::new();
    let mut plain = Vec::new();
    let mut instrumental = false;
    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("[instrumental]") {
            instrumental = true;
            continue;
        }
        let mut rest = line;
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            let end = rest
                .find(']')
                .ok_or_else(|| IslansiaError::InvalidConfig("crochet LRC non fermé".to_owned()))?;
            let tag = &rest[1..end];
            if let Some(timestamp) = parse_timestamp(tag) {
                timestamps.push(timestamp);
            }
            rest = &rest[end + 1..];
        }
        let text = rest.trim();
        if timestamps.is_empty() {
            if !line.starts_with('[') {
                plain.push(raw_line);
            }
        } else {
            for timestamp in timestamps {
                synced.push(LrcLine {
                    timestamp_ms: timestamp,
                    text: text.to_owned(),
                });
            }
        }
    }
    synced.sort_by_key(|line| line.timestamp_ms);
    if !synced.is_empty() {
        Ok(Lyrics::Synced(synced))
    } else if instrumental {
        Ok(Lyrics::Instrumental)
    } else if !plain.is_empty() {
        Ok(Lyrics::Unsynced(plain.join("\n")))
    } else {
        Ok(Lyrics::NotFound)
    }
}

fn parse_timestamp(tag: &str) -> Option<u64> {
    let (minutes, seconds) = tag.split_once(':')?;
    let minutes = minutes.parse::<u64>().ok()?;
    let seconds = seconds.parse::<f64>().ok()?;
    if !seconds.is_finite() || !(0.0..60.0).contains(&seconds) {
        return None;
    }
    Some(minutes.saturating_mul(60_000) + (seconds * 1000.0).round() as u64)
}

/// Aucune ligne n’est affichée en pause, même si le cache est rempli.
pub fn current_line(lyrics: &Lyrics, position_ms: u64, playing: bool) -> Option<&LrcLine> {
    if !playing {
        return None;
    }
    match lyrics {
        Lyrics::Synced(lines) => lines
            .iter()
            .rev()
            .find(|line| line.timestamp_ms <= position_ms),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct FailureCache {
    ttl_seconds: u64,
    failures: BTreeMap<String, u64>,
}

impl FailureCache {
    pub fn new(ttl_seconds: u64) -> Self {
        Self {
            ttl_seconds,
            failures: BTreeMap::new(),
        }
    }

    pub fn allows_request(&self, key: &str, now_unix: u64) -> bool {
        self.failures
            .get(key)
            .map(|failed_at| now_unix.saturating_sub(*failed_at) >= self.ttl_seconds)
            .unwrap_or(true)
    }

    pub fn record_failure(&mut self, key: &str, now_unix: u64) {
        self.failures.insert(key.to_owned(), now_unix);
    }

    pub fn clear_track(&mut self, key: &str) {
        self.failures.remove(key);
    }

    pub fn purge_expired(&mut self, now_unix: u64) {
        let ttl = self.ttl_seconds;
        self.failures
            .retain(|_, failed_at| now_unix.saturating_sub(*failed_at) < ttl);
    }
}

#[derive(Debug, Clone)]
struct CacheEntry {
    value: String,
    last_used: u64,
}

/// LRU borné en octets pour paroles et petits artefacts texte.
#[derive(Debug, Clone)]
pub struct BoundedLyricsCache {
    quota_bytes: usize,
    used_bytes: usize,
    entries: BTreeMap<String, CacheEntry>,
}

impl BoundedLyricsCache {
    pub fn new(quota_bytes: usize) -> Result<Self> {
        if quota_bytes == 0 {
            return Err(IslansiaError::InvalidConfig(
                "quota de cache nul".to_owned(),
            ));
        }
        Ok(Self {
            quota_bytes,
            used_bytes: 0,
            entries: BTreeMap::new(),
        })
    }

    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    pub fn get(&mut self, key: &str, now_unix: u64) -> Option<&str> {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_used = now_unix;
            return Some(entry.value.as_str());
        }
        None
    }

    pub fn insert(&mut self, key: &str, value: &str, now_unix: u64) {
        self.remove(key);
        if key.len() + value.len() > self.quota_bytes {
            return;
        }
        while self.used_bytes + key.len() + value.len() > self.quota_bytes {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| key.clone());
            match oldest {
                Some(oldest) => self.remove(&oldest),
                None => break,
            }
        }
        self.used_bytes += key.len() + value.len();
        self.entries.insert(
            key.to_owned(),
            CacheEntry {
                value: value.to_owned(),
                last_used: now_unix,
            },
        );
    }

    pub fn remove(&mut self, key: &str) {
        if let Some(entry) = self.entries.remove(key) {
            self.used_bytes = self
                .used_bytes
                .saturating_sub(key.len() + entry.value.len());
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.used_bytes = 0;
    }
}

#[derive(Debug, Clone)]
pub struct RetryPolicy {
    base_delay_ms: u64,
    max_delay_ms: u64,
}

impl RetryPolicy {
    pub fn new(base_delay_ms: u64, max_delay_ms: u64) -> Self {
        Self {
            base_delay_ms,
            max_delay_ms,
        }
    }

    /// `jitter` appartient à 0..1 et est fourni par l’appelant pour des tests déterministes.
    pub fn delay_ms(&self, attempt: u32, retry_after_ms: Option<u64>, jitter: f64) -> u64 {
        let exponential = self.base_delay_ms.saturating_mul(1_u64 << attempt.min(10));
        let jittered = (exponential as f64 * (0.5 + jitter.clamp(0.0, 1.0) * 0.5)) as u64;
        jittered
            .min(self.max_delay_ms)
            .max(retry_after_ms.unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_synchronise_et_ligne_courante_seulement_en_lecture() {
        let lyrics = parse_lrc("[00:01.00]première\n[00:03.50]troisième").unwrap();
        assert_eq!(current_line(&lyrics, 2_000, true).unwrap().text, "première");
        assert_eq!(
            current_line(&lyrics, 4_000, true).unwrap().text,
            "troisième"
        );
        assert!(current_line(&lyrics, 4_000, false).is_none());
    }

    #[test]
    fn paroles_simples_absentes_et_instrumental_sont_des_etats_normaux() {
        assert!(matches!(
            parse_lrc("ligne sans temps").unwrap(),
            Lyrics::Unsynced(_)
        ));
        assert!(matches!(parse_lrc("").unwrap(), Lyrics::NotFound));
        assert_eq!(parse_lrc("[instrumental]").unwrap(), Lyrics::Instrumental);
    }

    #[test]
    fn cache_echec_ttl_evite_tempete() {
        let mut cache = FailureCache::new(60);
        cache.record_failure("track", 100);
        assert!(!cache.allows_request("track", 159));
        assert!(cache.allows_request("track", 160));
        cache.record_failure("other", 100);
        cache.purge_expired(200);
        assert!(cache.allows_request("other", 200));
    }

    #[test]
    fn lru_respecte_quota_et_purge() {
        let mut cache = BoundedLyricsCache::new(12).unwrap();
        cache.insert("a", "1234", 1);
        cache.insert("b", "5678", 2);
        assert_eq!(cache.get("a", 3), Some("1234"));
        cache.insert("c", "abcd", 4);
        assert!(cache.used_bytes() <= 12);
        assert_eq!(cache.get("b", 5), None);
        cache.clear();
        assert_eq!(cache.used_bytes(), 0);
    }

    #[test]
    fn retry_after_est_prioritaire() {
        let policy = RetryPolicy::new(1_000, 30_000);
        assert_eq!(policy.delay_ms(2, Some(60_000), 0.5), 60_000);
        assert!(policy.delay_ms(2, None, 0.5) <= 30_000);
    }
}
