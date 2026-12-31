//! Runs the program with free homebrew games from `roms/`. They are not part of this repository.

mod common;
#[path = "common/small.rs"]
mod small;
use common::{different, root, Player};
use pocket_emulator::consoles::Console;
use pocket_emulator::store::crc16;
use pocket_emulator::wire;
use serde_json::json;
use std::path::{Path, PathBuf};

const TRAFFIC: &str = "Traffic_Escape_DS.nds"; // reacts to the pen
const DELVE: &str = "delve-v2.5.1.nds"; // reacts to buttons

/// None if the game or the core is not there. Then the test says so and ends.
fn rom(name: &str) -> Option<PathBuf> {
    let file = root().join("roms").join(name);
    let good = file.exists() && Console::of(&file).is_some_and(|console| root().join("vendor").join(console.core).exists());
    if !good {
        println!("SKIPPED: {name} or the core is missing");
    }
    good.then_some(file)
}

#[test]
fn pictures_come_in_time_and_the_pen_works() {
    let Some(rom) = rom(TRAFFIC) else { return };
    let home = tempfile::tempdir().unwrap();
    let mut player = Player::start(&rom, home.path());
    assert_eq!(player.hear("loaded")["state"], false);
    let pictures = player.watch(5.0);
    assert!(pictures.len() > 200 && pictures.iter().all(|picture| wire::picture(picture).is_some_and(|(width, height, _)| (width, height) == (256, 384))), "{}", pictures.len());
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

/// Wrong ending, half a file, no core: always an answer, never a crash
#[test]
fn damaged_games_of_all_consoles() {
    let home = tempfile::tempdir().unwrap();
    let start = |name: &str, content: &[u8], cores: &Path| {
        let file = home.path().join(name);
        std::fs::write(&file, content).unwrap();
        Player::with(cores, &file, home.path())
    };
    let vendor = root().join("vendor");
    let refused = |mut player: Player, why: &str, name: &str| {
        assert_eq!(player.hear("failed")["why"], why, "{name}");
        assert_eq!(player.child.wait().unwrap().code(), Some(1), "{name}");
    };
    for (id, other) in [("gb", "nes"), ("gbc", "md"), ("gba", "gb"), ("nes", "gba"), ("md", "nes"), ("nds", "gba")] {
        refused(start(&format!("wrong.{id}"), &small::small(other), &vendor), "no_game", id);
    }
    for id in ["gb", "gbc", "gba", "gg", "sms", "nes", "md", "pce"] {
        let name = format!("small.{id}");
        let whole = small::small(id);
        refused(start(&name, &whole[..0x180], &vendor), "no_game", id);
        refused(start(&name, &whole, home.path()), "no_emulator", id);
    }
    // Real games, cut in the middle. Some consoles can't know, then whatever is left runs.
    std::thread::scope(|scope| for name in ["libbet.gb", "ucity.gbc", "240p.gba", "waternet.gg", "gridrider.sms", "thwaite.nes", "breakout.md"] {
        let Some(rom) = rom(name) else { continue };
        let content = std::fs::read(rom).unwrap();
        let player = start(&format!("cut {name}"), &content[..content.len() / 2], &vendor);
        scope.spawn(move || {
            player.watch(2.0);
            let code = player.end(); // 1: refused, 0: it ran until we ended it
            assert!(code == 0 || code == 1, "{name} crashes: {code}");
        });
    });
}

/// European games have 50 pictures per second.
#[test]
fn european_speed() {
    let mut nes = small::small("nes");
    (nes[7], nes[12]) = (8, 1); // the newer format, which knows it
    let mut md = small::small("md");
    md[0x1F0..0x1F3].copy_from_slice(b"E  ");
    for (id, rom) in [("nes", nes), ("md", md)] {
        let core = Console::of(Path::new(&format!("a.{id}"))).unwrap().core;
        if !root().join("vendor").join(core).exists() {
            return println!("SKIPPED: the core is missing");
        }
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join(format!("europe.{id}"));
        std::fs::write(&file, rom).unwrap();
        let player = Player::start(&file, home.path());
        player.hear("loaded");
        player.hear("stats"); // the first second has the start in it
        let mut fps = [0; 5].map(|_| player.hear("stats")["fps"].as_f64().unwrap());
        fps.sort_by(f64::total_cmp); // the middle one, because a busy PC may cost a moment
        assert!((fps[2] - 50.0).abs() < 1.0, "{id}: {fps:?}");
        assert_eq!(player.end(), 0);
    }
}

/// `size`: of the picture, `keys`: something happens after these
fn runs(name: &str, size: (usize, usize), fps: f64, keys: &[u16]) {
    let Some(rom) = rom(name) else { return };
    let home = tempfile::tempdir().unwrap();
    let odd = home.path().join("Spiel \u{e4}\u{426}"); // games lie in folders with all kinds of names
    std::fs::create_dir_all(&odd).unwrap();
    let file = odd.join(name);
    std::fs::copy(rom, &file).unwrap();
    let mut player = Player::start(&file, home.path());
    player.hear("loaded");
    let pictures = player.watch(3.0);
    let speed = player.hear("stats")["fps"].as_f64().unwrap();
    assert!((speed - fps).abs() < 1.5, "{name}: {speed} pictures per second");
    let before = pictures.last().unwrap_or_else(|| panic!("{name}: no picture")).clone();
    let (width, height, dots) = wire::picture(&before).unwrap();
    assert_eq!((width, height), size, "{name}");
    assert!(dots.chunks(4).any(|dot| dot[..3] != dots[..3]), "{name}: an empty picture");
    let mut after = before.clone();
    for key in keys {
        player.input(1 << key, None);
        player.watch(0.2);
        player.input(0, None);
        after = player.watch(1.2).pop().unwrap_or(after);
    }
    assert!(different(&before, &after) > 100, "{name}: the buttons do nothing, {}", different(&before, &after));
    player.order(json!({"do": "pause"}));
    player.order(json!({"do": "save"}));
    player.hear("saved");
    player.order(json!({"do": "restore"}));
    player.hear("restored");
    let saved = player.watch(0.5).pop().expect("a picture after loading");
    player.order(json!({"do": "reset"}));
    player.order(json!({"do": "resume"}));
    player.watch(1.0);
    assert_eq!(player.end(), 0, "{name}");
    let mut player = Player::start(&file, home.path());
    assert_eq!(player.hear("loaded")["state"], true, "{name}");
    player.order(json!({"do": "pause"}));
    player.order(json!({"do": "restore"}));
    player.hear("restored");
    let again = player.watch(0.5).pop().unwrap();
    assert!(different(&saved, &again) < 500, "{name}: another place, {}", different(&saved, &again));
    assert_eq!(player.end(), 0, "{name}");
}

macro_rules! games {
    ($($test:ident: $file:literal, $size:expr, $fps:literal, $keys:expr;)*) => { $(#[test] fn $test() { runs($file, $size, $fps, &$keys) })* };
}

games! {
    game_boy: "libbet.gb", (160, 144), 59.7, [3, 8];
    game_boy_color: "ucity.gbc", (160, 144), 59.7, [3, 8];
    game_boy_advance: "240p.gba", (240, 160), 59.7, [5, 8];
    game_gear: "waternet.gg", (160, 144), 59.9, [0, 3, 6, 0];
    master_system: "gridrider.sms", (256, 192), 59.9, [0, 8];
    nes: "thwaite.nes", (256, 240), 60.1, [3, 8];
    mega_drive: "breakout.md", (320, 224), 59.9, [3, 8];
}

/// Two minutes of random buttons on every console at once: cargo test -p pocket-emulator --test play long -- --ignored
#[test]
#[ignore]
fn long() {
    let home = tempfile::tempdir().unwrap();
    let small = home.path().join("small.pce");
    std::fs::write(&small, small::small("pce")).unwrap();
    let games = [DELVE, "libbet.gb", "ucity.gbc", "240p.gba", "waternet.gg", "gridrider.sms", "thwaite.nes", "breakout.md"].iter().filter_map(|name| rom(name)).chain([small]);
    std::thread::scope(|scope| for (i, game) in games.enumerate() {
        let saves = home.path().join(i.to_string());
        scope.spawn(move || {
            let mut player = Player::start(&game, &saves);
            player.hear("loaded");
            let (mut random, mut pictures) = (i as u32 + 1, 0);
            for round in 0..240 {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                player.input((random >> 16) as u16 & 0xFFF, None);
                pictures += player.watch(0.5).len();
                if round % 40 == 39 {
                    player.order(json!({"do": if round % 80 == 39 { "save" } else { "restore" }}));
                }
            }
            println!("{}: {pictures} pictures", game.file_name().unwrap().to_string_lossy());
            assert!(pictures > 1000, "{game:?}: {pictures}");
            assert_eq!(player.end(), 0, "{game:?}");
        });
    });
}
