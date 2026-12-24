use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CROSS_COLORS: [(f32, f32, f32, &str); 6] = [
    (0.35, 0.95, 1.0, "Циан"),
    (0.55, 1.0, 0.35, "Лайм"),
    (1.0, 0.92, 0.35, "Жёлтый"),
    (1.0, 0.38, 0.62, "Розовый"),
    (1.0, 1.0, 1.0, "Белый"),
    (1.0, 0.55, 0.2, "Оранжевый"),
];

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct RecordEntry {
    pub mode: String,
    pub duration: u16,
    pub score: i32,
    pub accuracy: f32,
    pub kills: u32,
    pub headshots: u32,
    pub date: String,
    pub online: bool,
    pub name: String,
    pub place: u32,
    pub players: u32,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Profile {
    pub name: String,
    pub cm360: f32,
    pub dpi: f32,
    pub fov: f32,
    pub crosshair: usize,
    pub crosshair_scale: f32,
    pub show_fps: bool,
    pub records: Vec<RecordEntry>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Игрок".to_string(),
            cm360: 30.0,
            dpi: 800.0,
            fov: 95.0,
            crosshair: 0,
            crosshair_scale: 1.0,
            show_fps: true,
            records: Vec::new(),
        }
    }
}

impl Profile {
    pub fn sanitize(&mut self) {
        self.name = sanitize_name(&self.name);
        self.cm360 = self.cm360.clamp(5.0, 120.0);
        self.dpi = self.dpi.clamp(100.0, 6400.0);
        self.fov = self.fov.clamp(60.0, 120.0);
        if self.crosshair >= CROSS_COLORS.len() {
            self.crosshair = 0;
        }
        self.crosshair_scale = self.crosshair_scale.clamp(0.6, 2.0);
    }

    /// Degrees of rotation per mouse count (pixel).
    pub fn deg_per_count(&self) -> f32 {
        360.0 * 2.54 / (self.cm360.max(1.0) * self.dpi.max(1.0))
    }

    pub fn add_record(&mut self, e: RecordEntry) {
        self.records.push(e);
        self.records.sort_by(|a, b| b.score.cmp(&a.score));
        self.records.truncate(40);
    }
}

pub fn sanitize_name(s: &str) -> String {
    let cleaned: String = s
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(16)
        .collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        "Игрок".to_string()
    } else {
        cleaned
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("OrbArena")
}

fn profile_path() -> PathBuf {
    data_dir().join("profile.json")
}

pub fn load_profile() -> Profile {
    let path = profile_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<Profile>(&text) {
            Ok(mut p) => {
                p.sanitize();
                p
            }
            Err(_) => Profile::default(),
        },
        Err(_) => Profile::default(),
    }
}

pub fn save_profile(p: &Profile) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string_pretty(p) {
        let _ = std::fs::write(dir.join("profile.json"), text);
    }
}

/// Russian date like 23.12.2026
pub fn today_string() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    // Howard Hinnant's civil_from_days
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:02}.{:02}.{}", d, m, y)
}
