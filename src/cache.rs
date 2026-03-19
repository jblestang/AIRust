//! Cache local pour les données de marée (réutilisation sans re-scraping)

use crate::scraper::DayTideData;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fs;

/// Métadonnées du cache
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheMeta {
    pub port_id: String,
    pub fetched_at: String, // ISO 8601
    pub date_range: (String, String),
    pub num_days: usize,
}

/// Cache complet : métadonnées + données
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TideCache {
    pub meta: CacheMeta,
    pub days: Vec<DayTideData>,
}

fn cache_dir() -> std::path::PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("maree-harmoniques")
}

fn cache_path(port_id: &str) -> std::path::PathBuf {
    cache_dir().join(format!("{}.json", port_id))
}

/// Charge le cache depuis le disque (si existant)
pub fn load_cache(port_id: &str) -> Option<TideCache> {
    let path = cache_path(port_id);
    if !path.exists() {
        return None;
    }
    let json = fs::read_to_string(&path).ok()?;
    serde_json::from_str(&json).ok()
}

/// Sauvegarde le cache sur le disque
pub fn save_cache(cache: &TideCache, port_id: &str) -> Result<(), String> {
    let dir = cache_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = cache_path(port_id);
    let json = serde_json::to_string_pretty(cache).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

/// Fusionne les données du cache avec de nouvelles données (évite doublons).
/// Les jours sont toujours triés par date dans le cache.
pub fn merge_with_cache(
    existing: Option<TideCache>,
    mut new_days: Vec<DayTideData>,
    port_id: &str,
) -> TideCache {
    new_days.sort_by_key(|d| d.date);

    let mut all: std::collections::HashMap<NaiveDate, DayTideData> = std::collections::HashMap::new();
    if let Some(c) = existing {
        for d in c.days {
            all.insert(d.date, d);
        }
    }
    for d in new_days {
        all.insert(d.date, d);
    }
    let mut days: Vec<_> = all.into_values().collect();
    days.sort_by_key(|d| d.date);
    crate::scraper::fix_is_high_from_global_sequence(&mut days);

    let (start, end) = days
        .first()
        .zip(days.last())
        .map(|(a, b)| (a.date.to_string(), b.date.to_string()))
        .unwrap_or_else(|| ("".into(), "".into()));

    TideCache {
        meta: CacheMeta {
            port_id: port_id.to_string(),
            fetched_at: chrono::Utc::now().to_rfc3339(),
            date_range: (start, end),
            num_days: days.len(),
        },
        days,
    }
}
