use crate::map::MapId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CROSS_COLORS: [(f32, f32, f32, &str); 6] = [
    (0.35, 0.88, 1.0, "Голубой"),
    (0.42, 0.96, 0.92, "Аква"),
    (0.30, 0.55, 1.0, "Синий"),
    (0.68, 0.86, 1.0, "Ледяной"),
    (1.0, 1.0, 1.0, "Белый"),
    (0.26, 0.72, 0.96, "Небесный"),
];

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct RecordEntry {
    #[serde(default)]
    pub rules: String,
    pub mode: String,
    #[serde(default)]
    pub map: u8,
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
    #[serde(default)]
    pub hall: crate::drills::Library,
    pub name: String,
    pub cm360: f32,
    pub dpi: f32,
    pub fov: f32,
    pub crosshair: usize,
    pub crosshair_scale: f32,
    pub show_fps: bool,
    #[serde(default)]
    pub weapon: crate::weapon::Settings,
    #[serde(default)]
    pub map: u8,
    /// Unlimited-mode enemy speed multiplier index (see `sim::UNLIM_SPEEDS`).
    #[serde(default = "default_unlim_idx")]
    pub unlim_speed: usize,
    /// Unlimited-mode enemy size multiplier index (see `sim::UNLIM_SIZES`).
    #[serde(default = "default_unlim_idx")]
    pub unlim_size: usize,
    pub records: Vec<RecordEntry>,
}

fn default_unlim_idx() -> usize {
    crate::sim::UNLIM_DEFAULT
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            hall: Default::default(),
            name: "Игрок".to_string(),
            cm360: 30.0,
            dpi: 800.0,
            fov: 95.0,
            crosshair: 0,
            crosshair_scale: 1.0,
            show_fps: true,
            weapon: Default::default(),
            map: MapId::Sandstone.id(),
            unlim_speed: crate::sim::UNLIM_DEFAULT,
            unlim_size: crate::sim::UNLIM_DEFAULT,
            records: Vec::new(),
        }
    }
}

impl Profile {
    pub fn sanitize(&mut self) {
        self.hall.sanitize();
        self.weapon.sanitize();
        self.name = sanitize_name(&self.name);
        self.cm360 = self.cm360.clamp(5.0, 120.0);
        self.dpi = self.dpi.clamp(100.0, 6400.0);
        self.fov = self.fov.clamp(60.0, 120.0);
        if self.crosshair >= CROSS_COLORS.len() {
            self.crosshair = 0;
        }
        self.crosshair_scale = self.crosshair_scale.clamp(0.6, 2.0);
        self.map = MapId::from_id(self.map).id();
        if self.unlim_speed >= crate::sim::UNLIM_SPEEDS.len() {
            self.unlim_speed = crate::sim::UNLIM_DEFAULT;
        }
        if self.unlim_size >= crate::sim::UNLIM_SIZES.len() {
            self.unlim_size = crate::sim::UNLIM_DEFAULT;
        }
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

fn write_profile(path: &std::path::Path, p: &Profile) -> std::io::Result<()> {
    use std::{fs, io::Write};
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create(&temp)?;
    file.write_all(&serde_json::to_vec_pretty(p)?)?;
    file.sync_all()?;
    drop(file);
    // Keep an unreadable old profile available for manual recovery.
    if let Ok(old) = fs::read(path) {
        if serde_json::from_slice::<Profile>(&old).is_err() {
            fs::write(path.with_extension("invalid.bak"), old)?;
        }
    }
    fs::rename(temp, path)
}

pub fn save_profile(p: &Profile) -> bool {
    std::fs::create_dir_all(data_dir()).and_then(|_| write_profile(&profile_path(), p)).is_ok()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_profile_replacement_keeps_records_and_recovers_partial_writes() {
        let dir = std::env::temp_dir().join(format!("orb-profile-test-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.json");
        std::fs::write(&path,"{").unwrap();
        let mut profile = Profile::default();
        profile.weapon.recoil = true;
        profile.weapon.strength = [25,75,105,200];
        profile.weapon.preset = 2;
        write_profile(&path,&profile).unwrap();
        assert_eq!(std::fs::read_to_string(path.with_extension("invalid.bak")).unwrap(),"{");
        profile.weapon.spread = true;
        profile.weapon.intensity = 45;
        profile.records.push(serde_json::from_str(r#"{"mode":"arena","duration":30,"score":70,"accuracy":50,"kills":1,"headshots":0,"date":"1","online":false,"name":"X","place":1,"players":1}"#).unwrap());
        write_profile(&path,&profile).unwrap();
        let mut loaded: Profile = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(loaded.weapon,profile.weapon);
        assert_eq!(loaded.records[0].score,70);
        loaded.weapon.preset=99;
        loaded.weapon.intensity=400;
        loaded.weapon.strength[0]=0;
        loaded.sanitize();
        assert_eq!((loaded.weapon.preset,loaded.weapon.intensity,loaded.weapon.strength[0]),(0,200,5));
        std::fs::remove_file(path.with_extension("invalid.bak")).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn legacy_profile_and_record_default_map_to_sandstone() {
        let legacy = r#"{
            "name":"Игрок","cm360":30.0,"dpi":800.0,"fov":95.0,
            "crosshair":2,"crosshair_scale":1.0,"show_fps":true,
            "records":[{
                "mode":"arena","duration":60,"score":500,"accuracy":75.0,
                "kills":5,"headshots":2,"date":"24.12.2026","online":false,
                "name":"Игрок","place":1,"players":1
            }]
        }"#;
        let mut p: Profile = serde_json::from_str(legacy).expect("legacy profile must parse");
        assert_eq!(p.weapon,crate::weapon::Settings::default());
        assert_eq!(p.map, MapId::Sandstone.id());
        assert_eq!(p.records[0].map, MapId::Sandstone.id());
        p.sanitize();
        assert_eq!(p.map, 0);
        assert_eq!(p.records[0].map, 0);
    }

    #[test]
    fn profile_map_round_trips_sanitizes_and_records_keep_old_arena() {
        let mut p = Profile { name: "Тест".into(), map: MapId::OldArena.id(), ..Profile::default() };
        p.records.push(RecordEntry {
            rules: String::new(),
            mode: "static".into(),
            map: MapId::OldArena.id(),
            duration: 30,
            score: 1234,
            accuracy: 88.5,
            kills: 12,
            headshots: 4,
            date: "24.12.2026".into(),
            online: false,
            name: "Тест".into(),
            place: 1,
            players: 1,
        });
        let text = serde_json::to_string(&p).unwrap();
        let back: Profile = serde_json::from_str(&text).unwrap();
        assert_eq!(back.map, 4);
        assert_eq!(back.records[0].map, 4);

        let mut bad = back.clone();
        bad.map = 99;
        bad.sanitize();
        assert_eq!(bad.map, 0);
        assert_eq!(bad.records[0].map, 4);
    }

    #[test]
    fn cm360_dpi_formula_matches_degrees_per_mouse_count() {
        // 30 cm/360 at 800 DPI: 360 * 2.54 / (30 * 800) = 0.0381 deg per count.
        let p = Profile { cm360: 30.0, dpi: 800.0, ..Profile::default() };
        assert!((p.deg_per_count() - 0.0381).abs() < 1e-6);
        // Halving cm/360 doubles sensitivity; doubling DPI halves it.
        let faster = Profile { cm360: 15.0, ..p.clone() };
        assert!((faster.deg_per_count() - 2.0 * p.deg_per_count()).abs() < 1e-6);
        let denser = Profile { dpi: 1600.0, ..p.clone() };
        assert!((denser.deg_per_count() - 0.5 * p.deg_per_count()).abs() < 1e-6);
        // A full 360 turn needs the stated number of counts at any DPI.
        let counts_for_turn = 360.0 / p.deg_per_count();
        assert!((counts_for_turn - 30.0 * 800.0 / 2.54).abs() < 1.0);
        // Sanitised bounds keep the value finite and positive.
        let mut extreme = Profile { cm360: 0.0, dpi: 0.0, ..Profile::default() };
        extreme.sanitize();
        assert!(extreme.deg_per_count().is_finite() && extreme.deg_per_count() > 0.0);
    }

    #[test]
    fn crosshair_colors_stay_in_the_blue_black_family() {
        for (r, _g, b, name) in CROSS_COLORS {
            assert!(!name.is_empty());
            assert!(b >= r, "{name} is warmer than blue");
            assert!(r <= b + 0.001);
        }
    }

    #[test]
    fn unlimited_settings_default_for_legacy_profiles_and_sanitize_out_of_range() {
        let legacy = r#"{
            "name":"Игрок","cm360":30.0,"dpi":800.0,"fov":95.0,
            "crosshair":0,"crosshair_scale":1.0,"show_fps":true,"records":[]
        }"#;
        let mut p: Profile = serde_json::from_str(legacy).expect("legacy profile parses");
        assert_eq!(p.unlim_speed, crate::sim::UNLIM_DEFAULT);
        assert_eq!(p.unlim_size, crate::sim::UNLIM_DEFAULT);
        assert_eq!(crate::sim::UNLIM_SPEEDS[p.unlim_speed], 1.0);
        assert_eq!(crate::sim::UNLIM_SIZES[p.unlim_size], 1.0);
        p.unlim_speed = 5;
        p.unlim_size = 4;
        p.sanitize();
        assert_eq!(p.unlim_speed, 5);
        assert_eq!(p.unlim_size, 4);
        let text = serde_json::to_string(&p).unwrap();
        let back: Profile = serde_json::from_str(&text).unwrap();
        assert_eq!(back.unlim_speed, 5);
        assert_eq!(back.unlim_size, 4);

        let mut bad = back.clone();
        bad.unlim_speed = 99;
        bad.unlim_size = 99;
        bad.sanitize();
        assert_eq!(bad.unlim_speed, crate::sim::UNLIM_DEFAULT);
        assert_eq!(bad.unlim_size, crate::sim::UNLIM_DEFAULT);
    }
}
