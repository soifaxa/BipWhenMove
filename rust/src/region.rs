use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Region {
    pub fn is_valid(self) -> bool {
        self.width >= 2 && self.height >= 2
    }

    pub fn label(self) -> String {
        format!(
            "left={}, top={}, width={}, height={}",
            self.left, self.top, self.width, self.height
        )
    }
}

fn exe_dir() -> Option<PathBuf> {
    env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.to_path_buf()))
}

fn appdata_dir() -> PathBuf {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("USERPROFILE")
                .map(|home| PathBuf::from(home).join("AppData").join("Roaming"))
                .unwrap_or_else(|| PathBuf::from("."))
        })
        .join("BipWhenMove")
}

pub fn last_zone_path() -> PathBuf {
    appdata_dir().join("last_zone.json")
}

fn read_region(path: &PathBuf) -> Option<Region> {
    let text = fs::read_to_string(path).ok()?;
    let region = serde_json::from_str::<Region>(&text).ok()?;
    region.is_valid().then_some(region)
}

pub fn load_last_zone() -> Option<Region> {
    if let Some(region) = read_region(&last_zone_path()) {
        return Some(region);
    }

    // One-time migration from the previous location next to the executable.
    if let Some(dir) = exe_dir() {
        if let Some(region) = read_region(&dir.join("last_zone.json")) {
            let _ = save_last_zone(region);
            return Some(region);
        }
    }
    None
}

pub fn save_last_zone(region: Region) -> std::io::Result<()> {
    let dir = appdata_dir();
    fs::create_dir_all(&dir)?;
    let path = dir.join("last_zone.json");
    let text = serde_json::to_string_pretty(&region)?;
    fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_label_and_validity() {
        let region = Region {
            left: 10,
            top: 20,
            width: 80,
            height: 40,
        };
        assert!(region.is_valid());
        assert_eq!(region.label(), "left=10, top=20, width=80, height=40");
        assert!(!Region {
            left: 0,
            top: 0,
            width: 1,
            height: 10
        }
        .is_valid());
    }

    #[test]
    fn last_zone_path_is_under_appdata() {
        let path = last_zone_path();
        let text = path.to_string_lossy().to_lowercase();
        assert!(text.contains("appdata"));
        assert!(text.ends_with("bipwhenmove\\last_zone.json") || text.ends_with("bipwhenmove/last_zone.json"));
    }
}
