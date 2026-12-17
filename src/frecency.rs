use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use xdg::BaseDirectories;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct FrecencyRecord {
    pub count: u32,
    pub last: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Frecency {
    version: u32,
    modes: HashMap<String, HashMap<String, FrecencyRecord>>,
}

impl Default for Frecency {
    fn default() -> Self {
        Self {
            version: 1,
            modes: HashMap::new(),
        }
    }
}

fn frecency_path() -> Option<PathBuf> {
    let base = BaseDirectories::new().ok()?;
    Some(base.get_cache_home().join("ahoiprank/frecency.json"))
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Frecency {
    pub fn load() -> Self {
        let Some(path) = frecency_path() else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(mut parsed) = serde_json::from_str::<Self>(&raw) else {
            return Self::default();
        };
        if parsed.version != 1 {
            return Self::default();
        }
        for bucket in parsed.modes.values_mut() {
            bucket.retain(|_, r| r.count > 0);
        }
        parsed
    }

    pub fn save(&self) {
        let Some(path) = frecency_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(json) = serde_json::to_vec(self) else {
            return;
        };
        // Atomic write via temp file + rename (same guarantee as QSaveFile)
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }

    pub fn bump(&mut self, mode: &str, id: &str) {
        if id.is_empty() {
            return;
        }
        let rec = self
            .modes
            .entry(mode.to_string())
            .or_default()
            .entry(id.to_string())
            .or_default();
        rec.count = (rec.count + 1).min(200);
        rec.last = now_secs();
    }

    pub fn score(&self, mode: &str, id: &str) -> f64 {
        let Some(r) = self.modes.get(mode).and_then(|b| b.get(id)) else {
            return 0.0;
        };
        let age = now_secs() - r.last;
        let weight = if age < 6 * 3600 {
            100.0
        } else if age < 24 * 3600 {
            80.0
        } else if age < 7 * 86400 {
            60.0
        } else if age < 30 * 86400 {
            40.0
        } else if age < 90 * 86400 {
            20.0
        } else {
            10.0
        };
        r.count as f64 * weight
    }

    pub fn prune<'a>(&mut self, mode: &str, live_ids: impl IntoIterator<Item = &'a str>) {
        let Some(bucket) = self.modes.get_mut(mode) else {
            return;
        };
        let live: HashSet<&str> = live_ids.into_iter().collect();
        if live.is_empty() {
            return;
        }
        bucket.retain(|k, _| live.contains(k.as_str()));
    }
}
