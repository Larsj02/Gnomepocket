//! Runs the program with free homebrew games from `roms/`. They are not part of this repository.

use pocket_emulator::store::crc16;
use pocket_emulator::wire::{self, INPUT, PICTURE, TEXT};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

const TRAFFIC: &str = "Traffic_Escape_DS.nds"; // reacts to the pen
const DELVE: &str = "delve-v2.5.1.nds"; // reacts to buttons

struct Player {
    child: Child,
    pipe: Option<ChildStdin>,
    news: Receiver<(u8, Vec<u8>)>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// None if the game or the core is not there. Then the test says so and ends.
fn rom(name: &str) -> Option<PathBuf> {
    let file = root().join("roms").join(name);
    let good = file.exists() && root().join("vendor/melondsds_libretro.dll").exists();
    if !good {
        println!("SKIPPED: {name} or the core is missing");
    }
    good.then_some(file)
}

impl Player {
    fn start(rom: &Path, saves: &Path) -> Player {
        let mut child = Command::new(env!("CARGO_BIN_EXE_pocket-emulator"))
            .arg(root().join("vendor/melondsds_libretro.dll")).arg(rom).arg(saves).arg("0")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let (send, news) = mpsc::channel();
        let mut out = child.stdout.take().unwrap();
        std::thread::spawn(move || while let Ok(part) = wire::read(&mut out) {
            if send.send(part).is_err() {
                return;
            }
        });
        Player { pipe: child.stdin.take(), child, news }
    }

    fn order(&mut self, text: Value) {
        wire::write_text(self.pipe.as_mut().unwrap(), &text).unwrap();
    }

    fn input(&mut self, buttons: u16, pen: Option<(u8, u8)>) {
        let [low, high] = buttons.to_le_bytes();
        let (x, y) = pen.unwrap_or_default();
        wire::write(self.pipe.as_mut().unwrap(), INPUT, &[low, high, pen.is_some() as u8, x, y]).unwrap();
    }

    /// The next message of this kind
    fn hear(&self, is: &str) -> Value {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let (kind, content) = self.news.recv_timeout(end.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("no {is}"));
            if kind == TEXT {
                let text: Value = serde_json::from_slice(&content).unwrap();
                if text["is"] == is {
                    return text;
                }
            }
        }
    }

    /// All pictures of the next seconds
    fn watch(&self, seconds: f32) -> Vec<Vec<u8>> {
        let end = Instant::now() + Duration::from_secs_f32(seconds);
        let mut all = Vec::new();
        while let Ok((kind, content)) = self.news.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if kind == PICTURE {
                all.push(content);
            }
        }
        all
    }

    fn end(mut self) -> i32 {
        drop(self.pipe.take());
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.code().unwrap();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("it stays behind")
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn different(one: &[u8], two: &[u8]) -> usize {
    one.chunks(4).zip(two.chunks(4)).filter(|(a, b)| a[..3] != b[..3]).count()
}

#[test]
fn pictures_come_in_time_and_the_pen_works() {
    let Some(rom) = rom(TRAFFIC) else { return };
    let home = tempfile::tempdir().unwrap();
    let mut player = Player::start(&rom, home.path());
    assert_eq!(player.hear("loaded")["state"], false);
    let pictures = player.watch(5.0);
    assert!(pictures.len() > 200 && pictures.iter().all(|picture| picture.len() == 256 * 384 * 4), "{}", pictures.len());
    let fps = player.hear("stats")["fps"].as_f64().unwrap();
    assert!((fps - 59.8).abs() < 1.0, "{fps}");
    let menu = pictures.last().unwrap().clone();
    player.input(0, Some((22, 40)));
    player.watch(0.2);
    player.input(0, None);
    let level = player.watch(3.0).pop().unwrap();
    assert!(different(&menu, &level) > 20000, "{}", different(&menu, &level));
    assert_eq!(player.end(), 0);
}

#[test]
fn buttons_pause_and_saved_states() {
    let Some(rom) = rom(DELVE) else { return };
    let home = tempfile::tempdir().unwrap();
    let mut player = Player::start(&rom, home.path());
    player.hear("loaded");
    player.order(json!({"do": "restore"}));
    assert_eq!(player.hear("failed")["why"], "no_state");
    let press = |player: &mut Player, button: u16| {
        player.input(1 << button, None);
        player.watch(0.15);
        player.input(0, None);
        player.watch(1.0).pop()
    };
    let before = player.watch(3.0).pop().unwrap();
    let mut after = before.clone();
    for button in [3, 8, 0] { // Start, A, B
        after = press(&mut player, button).unwrap_or(after);
    }
    assert!(different(&before, &after) > 500, "{}", different(&before, &after));
    player.order(json!({"do": "pause"}));
    player.watch(0.3);
    assert_eq!(player.watch(0.7).len(), 0, "paused");
    player.order(json!({"do": "save"}));
    player.hear("saved");
    player.order(json!({"do": "restore"}));
    player.hear("restored");
    let saved = player.watch(0.5).pop().expect("a picture after loading, also while paused");
    player.order(json!({"do": "reset"}));
    player.order(json!({"do": "resume"}));
    let other = player.watch(1.0).pop().unwrap();
    assert!(different(&saved, &other) > 500);
    assert_eq!(player.end(), 0);
    // Another run of the program continues at the same place.
    let mut player = Player::start(&rom, home.path());
    assert_eq!(player.hear("loaded")["state"], true);
    player.order(json!({"do": "pause"}));
    player.order(json!({"do": "restore"}));
    player.hear("restored");
    let again = player.watch(0.5).pop().unwrap();
    assert!(different(&saved, &again) < 500, "{}", different(&saved, &again));
    assert_eq!(player.end(), 0);
}

#[test]
fn nonsense_is_refused() {
    if rom(DELVE).is_none() { return }
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("holiday.nds");
    std::fs::write(&file, vec![7; 5000]).unwrap();
    // Looks like a bought game, but the program inside cannot be read.
    let mut locked = vec![0u8; 0x20000];
    locked[0x20..0x24].copy_from_slice(&0x4000u32.to_le_bytes());
    let sum = crc16(&locked[..0x15E]);
    locked[0x15E..0x160].copy_from_slice(&sum.to_le_bytes());
    let other = home.path().join("locked.nds");
    std::fs::write(&other, locked).unwrap();
    for (file, why) in [(file, "no_game"), (other, "encrypted"), (home.path().join("missing.nds"), "unreadable")] {
        let mut player = Player::start(&file, home.path());
        assert_eq!(player.hear("failed")["why"], why);
        assert_eq!(player.child.wait().unwrap().code(), Some(1));
    }
}
