//! What the app remembers, in one JSON file.

use crate::wow;
use gnomelink::folder;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Folders with games, and single games
    pub places: Vec<PathBuf>,
    pub volume: u32,
    /// Folders of WoW that the user has shown us, besides those we find
    pub wow: Vec<PathBuf>,
    /// Folder of a version of WoW -> does the user want us there? The key is from `folder::key`.
    pub versions: HashMap<String, bool>,
    /// Closing the window keeps the app next to the clock.
    pub tray: bool,
    /// Install new versions without a question
    pub updates: bool,
    /// Color of the case, chosen in the game, starting with 1
    pub color: u16,
    /// The user has read what this is.
    pub accepted: bool,
    /// Game -> when it was played last, in seconds since 1970
    pub played: HashMap<String, u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { places: Vec::new(), volume: 60, wow: Vec::new(), versions: HashMap::new(), tray: true, updates: true, color: 1, accepted: false, played: HashMap::new() }
    }
}

fn file(home: &Path) -> PathBuf {
    home.join("settings.json")
}

impl Settings {
    /// A missing or damaged file means a fresh start. A damaged one is kept next to it.
    pub fn load(home: &Path) -> Settings {
        let mut settings = Settings::default();
        let Ok(text) = fs::read_to_string(file(home)) else { return settings };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            let _ = fs::rename(file(home), home.join("settings.damaged.json"));
            return settings;
        };
        let path = |value: &Value| value.as_str().map(PathBuf::from);
        settings.places = value["places"].as_array().into_iter().flatten().filter_map(path).collect();
        settings.volume = value["volume"].as_u64().unwrap_or(60).min(100) as u32;
        settings.wow = value["wow"].as_array().into_iter().flatten().filter_map(path).collect();
        settings.versions = value["versions"].as_object().into_iter().flatten().filter_map(|(key, on)| Some((key.clone(), on.as_bool()?))).collect();
        settings.tray = value["tray"].as_bool().unwrap_or(true);
        settings.updates = value["updates"].as_bool().unwrap_or(true);
        settings.color = value["color"].as_u64().unwrap_or(1) as u16;
        settings.accepted = value["accepted"].as_bool().unwrap_or(false);
        settings.played = value["played"].as_object().into_iter().flatten().filter_map(|(key, time)| Some((key.clone(), time.as_u64()?))).collect();
        settings
    }

    /// Does this version of the game get the device?
    pub fn wants(&self, game: &Path) -> bool {
        self.versions.get(&folder::key(game)).copied().unwrap_or_else(|| !wow::is_test(game))
    }

    pub fn save(&self, home: &Path) -> io::Result<()> {
        fs::create_dir_all(home)?;
        let text = json!({
            "places": self.places, "volume": self.volume, "wow": self.wow, "versions": self.versions, "tray": self.tray, "updates": self.updates,
            "color": self.color, "accepted": self.accepted, "played": self.played,
        });
        let new = home.join("settings.json.new");
        fs::write(&new, serde_json::to_vec_pretty(&text)?)?;
        fs::rename(new, file(home))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_remembers() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(home.path()), Settings::default());
        let settings = Settings {
            places: vec![r"C:\Spiele äöü".into()], volume: 5, wow: vec!["D:/WoW".into()], versions: [("d:\\wow\\_retail_".into(), false)].into(), tray: false, updates: false, color: 4,
            accepted: true, played: [("a".into(), 7)].into(),
        };
        settings.save(home.path()).unwrap();
        assert_eq!(Settings::load(home.path()), settings);
        fs::write(file(home.path()), "{ half").unwrap();
        assert_eq!(Settings::load(home.path()), Settings::default());
        assert!(home.path().join("settings.damaged.json").exists());
    }
}
