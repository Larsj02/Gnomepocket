//! Finds games and their titles. Files are only read, never changed.

use crate::icons::{Icon, SIDE};
use pocket_emulator::consoles::{Console, HEAD};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const DEPTH: usize = 5; // folders inside folders
const MOST: usize = 2000;
const PICTURE: u64 = 0x20; // place of the icon in the banner: 16 squares of 8 x 8 dots with 4 bits, then 16 colors
const TITLE: u64 = 0x240; // place of the titles in the banner, each 0x100 bytes: Japanese, English, French, German, Italian, Spanish

#[derive(Clone)]
pub struct Game {
    pub console: &'static Console,
    /// Names this file as long as it stays where it is
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    /// What stands below the title
    pub more: String,
    pub maker: String,
    pub icon: Option<Icon>,
}

impl Game {
    /// `icon`: number of its icon on all sheets, starting with 1
    pub fn view(&self, icon: Option<usize>) -> Value {
        json!({"id": self.id, "console": self.console.id, "title": self.title, "more": some(&self.more), "maker": some(&self.maker), "icon": icon})
    }

    /// Title in one line
    pub fn name(&self) -> String {
        format!("{} {}", self.title, self.more).trim().into()
    }
}

fn some(text: &str) -> Option<&str> {
    Some(text).filter(|text| !text.is_empty())
}

/// Reads each file only once.
#[derive(Default)]
pub struct Library {
    known: HashMap<PathBuf, (Option<SystemTime>, Option<Game>)>,
}

impl Library {
    /// All games in these places, by title. `language`: two letters
    pub fn games(&mut self, places: &[PathBuf], language: &str) -> Vec<Game> {
        let mut files = Vec::new();
        places.iter().for_each(|place| collect(place, DEPTH, &mut files));
        files.sort();
        files.dedup();
        let mut games: Vec<Game> = files.into_iter().filter_map(|path| {
            let time = fs::metadata(&path).and_then(|data| data.modified()).ok();
            match self.known.get(&path) {
                Some((known, game)) if *known == time => game.clone(),
                _ => {
                    let game = read(&path, language);
                    self.known.insert(path, (time, game.clone()));
                    game
                }
            }
        }).collect();
        games.sort_by_cached_key(|game| game.name().to_lowercase());
        games
    }
}

fn collect(place: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    if files.len() >= MOST {
        return;
    }
    if place.is_dir() {
        let inside = fs::read_dir(place).into_iter().flatten().flatten();
        // Links could lead back here.
        inside.filter(|entry| depth > 0 && entry.file_type().is_ok_and(|kind| !kind.is_symlink())).for_each(|entry| collect(&entry.path(), depth - 1, files));
    } else if Console::of(place).is_some() {
        files.push(place.into());
    }
}

/// None if this is no game.
fn read(path: &Path, language: &str) -> Option<Game> {
    let mut file = File::open(path).ok()?;
    let mut head = [0; HEAD];
    file.read_exact(&mut head).ok()?;
    let console = Console::of(path)?;
    if !console.is_game(&head, file.metadata().ok()?.len()) {
        return None;
    }
    let id = path.to_string_lossy().to_lowercase().bytes().fold(0xCBF29CE484222325u64, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x100000001B3));
    let id = format!("{:08x}", (id ^ id >> 32) as u32);
    let name = path.file_stem()?.to_string_lossy().into_owned();
    if console.screen.is_some() { // only DS games have a title and a picture for people
        return Some(Game { console, id, path: path.into(), title: name, more: String::new(), maker: String::new(), icon: None });
    }
    let banner = u32::from_le_bytes(head[0x68..0x6C].try_into().unwrap()) as u64;
    let mut title = |i: u64| {
        let mut text = [0; 0x100];
        file.seek(SeekFrom::Start(banner + TITLE + i * 0x100)).ok()?;
        file.read_exact(&mut text).ok()?;
        let units: Vec<u16> = text.chunks(2).map(|two| u16::from_le_bytes([two[0], two[1]])).take_while(|unit| *unit != 0).collect();
        let text: String = String::from_utf16_lossy(&units).chars().filter(|c| *c == '\n' || !c.is_control() && *c != '\u{FFFD}').collect();
        (!text.trim().is_empty()).then_some(text)
    };
    let own = ["ja", "en", "fr", "de", "it", "es"].iter().position(|known| *known == language).unwrap_or(1) as u64;
    let text = if banner == 0 { None } else { title(own).or_else(|| title(1)) }.unwrap_or_default();
    let mut lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let maker = if lines.len() > 1 { lines.pop().unwrap() } else { "" }.to_string();
    let title = if lines.is_empty() { name } else { lines.remove(0).into() };
    let more = lines.join(" ");
    let mut picture = [0; 0x220];
    let has = banner > 0 && file.seek(SeekFrom::Start(banner + PICTURE)).is_ok() && file.read_exact(&mut picture).is_ok();
    let icon = has.then(|| icon(&picture)).flatten();
    Some(Game { console, id, path: path.into(), title, more, maker, icon })
}

/// None if there is nothing to see.
fn icon(data: &[u8; 0x220]) -> Option<Icon> {
    let mut icon = vec![0; SIDE * SIDE * 4];
    for i in 0..SIDE * SIDE {
        let color = (data[i / 2] >> (i % 2 * 4) & 15) as usize;
        if color == 0 {
            continue; // the first one is clear
        }
        let (square, x, y) = (i / 64, i % 8, i / 8 % 8);
        let at = ((square / 4 * 8 + y) * SIDE + square % 4 * 8 + x) * 4;
        let value = u16::from_le_bytes([data[0x200 + color * 2], data[0x201 + color * 2]]);
        let part = |shift: u16| ((value >> shift & 31) * 255 / 31) as u8;
        icon[at..at + 4].copy_from_slice(&[part(10), part(5), part(0), 255]);
    }
    icon.iter().any(|dot| *dot > 0).then_some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pocket_emulator::store::crc16;

    pub fn rom(titles: &[&str]) -> Vec<u8> {
        let mut rom = vec![0; 0x1000];
        rom[0x68..0x6C].copy_from_slice(&(if titles.is_empty() { 0 } else { 0x400u32 }).to_le_bytes());
        for (i, title) in titles.iter().enumerate() {
            for (k, unit) in title.encode_utf16().enumerate() {
                rom[0x640 + i * 0x100 + k * 2..][..2].copy_from_slice(&unit.to_le_bytes());
            }
        }
        let sum = crc16(&rom[..0x15E]);
        rom[0x15E..0x160].copy_from_slice(&sum.to_le_bytes());
        rom
    }

    #[test]
    fn titles_in_the_own_language() {
        let home = tempfile::tempdir().unwrap();
        let deep = home.path().join("a").join("b");
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("one.NDS"), rom(&["", "The Cave\nof Doom\nGnome Inc", "", "Die Höhle\nGnome Inc"])).unwrap();
        fs::write(home.path().join("two.nds"), rom(&["", "Zoo", "", ""])).unwrap();
        fs::write(home.path().join("Bare Name.nds"), rom(&[])).unwrap();
        fs::write(home.path().join("fake.nds"), "no game").unwrap();
        fs::write(home.path().join("read me.txt"), "no game").unwrap();
        let single = deep.join("one.NDS"); // also inside the folder, must not come twice
        let places = [home.path().to_path_buf(), single, home.path().join("missing")];
        let list = |language| Library::default().games(&places, language).into_iter().map(|game| (game.name(), game.maker)).collect::<Vec<_>>();
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(list("de"), [pair("Bare Name", ""), pair("Die Höhle", "Gnome Inc"), pair("Zoo", "")]);
        assert_eq!(list("en"), [pair("Bare Name", ""), pair("The Cave of Doom", "Gnome Inc"), pair("Zoo", "")]);
    }

    #[test]
    fn title_and_icon_of_a_game() {
        let home = tempfile::tempdir().unwrap();
        let (file, places) = (home.path().join("a.nds"), [home.path().to_path_buf()]);
        let mut data = rom(&["", "The Cave\nof Doom\nGnome Inc"]);
        fs::write(&file, &data).unwrap();
        let game = Library::default().games(&places, "en").remove(0);
        assert_eq!((game.title.as_str(), game.more.as_str(), game.icon), ("The Cave", "of Doom", None));
        data[0x420 + 32 + 4] = 0x20; // second square, second line, second dot: color 2
        data[0x620 + 4..0x620 + 6].copy_from_slice(&0x7C1Fu16.to_le_bytes()); // red and blue
        fs::write(&file, &data).unwrap();
        let icon = Library::default().games(&places, "en").remove(0).icon.unwrap();
        let dots: Vec<usize> = (0..SIDE * SIDE).filter(|i| icon[i * 4 + 3] > 0).collect();
        assert_eq!((dots, &icon[(SIDE + 9) * 4..][..4]), (vec![SIDE + 9], &[255, 0, 255, 255][..]));
    }

    #[test]
    fn games_of_all_consoles() {
        let home = tempfile::tempdir().unwrap();
        let mut nes = vec![0; 24592];
        nes[..6].copy_from_slice(b"NES\x1A\x01\x01");
        for (name, data) in [("Cave.nes", &nes[..]), ("Cut Off.nes", &nes[..9000]), ("Zoo (Europe).sms", &[1; 0x8000]), ("Tiny.pce", &[1; 0x100]), ("Fake.gba", &[1; 0x8000])] {
            fs::write(home.path().join(name), data).unwrap();
        }
        let games = Library::default().games(&[home.path().to_path_buf()], "en");
        let list: Vec<_> = games.iter().map(|game| (game.console.id, game.name())).collect();
        assert_eq!(list, [("nes", "Cave".to_string()), ("sms", "Zoo (Europe)".to_string())]);
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let home = tempfile::tempdir().unwrap();
        let (file, places) = (home.path().join("a.nds"), [home.path().to_path_buf()]);
        let mut library = Library::default();
        fs::write(&file, "still copying").unwrap();
        assert!(library.games(&places, "en").is_empty());
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&file, rom(&["", "Done"])).unwrap();
        assert_eq!(library.games(&places, "en")[0].title, "Done");
    }
}
