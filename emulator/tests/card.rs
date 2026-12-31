//! What a game saves on its card must survive, even if the program is killed. The free games never save on the card,
//! so this test builds the smallest game that does: it adds one to the first byte each time it starts.

mod common;
#[path = "common/small.rs"]
mod small;
use common::{root, Player};
use small::{advance, small};
use pocket_emulator::consoles::CONSOLES;
use pocket_emulator::store::{is_game, is_encrypted};
use pocket_emulator::wire;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

fn program() -> Vec<u32> {
    let mut code = vec![
        0xE3A00301, 0xE3800C01, // r0 = 0x04000100, the registers of the card are at +A0
        0xE3A01000, 0xE2803C01, 0xE1C310B4, // [0x04000204] = 0: the card belongs to this processor
    ];
    let mut calls = Vec::new();
    // One byte to the card and one back in r1. `hold`: more bytes of this command follow.
    let mut send = |code: &mut Vec<u32>, byte: Option<u32>, hold: bool| {
        code.push(byte.map_or(0xE1A01006, |byte| 0xE3A01000 | byte)); // r1 = the byte, or r6
        code.push(0xE3A02CA0); // r2 = 0xA000: card on, saving part
        if hold {
            code.push(0xE3822040); // r2 |= 0x40
        }
        calls.push(code.len());
        code.push(0);
    };
    for (byte, hold) in [(3, true), (0, true), (0, true), (0, false)] { // read address 0
        send(&mut code, Some(byte), hold);
    }
    code.extend([0xE2816001, 0xE20660FF]); // r6 = (r1 + 1) & 0xFF
    send(&mut code, Some(6), false); // allow writing
    for (byte, hold) in [(Some(2), true), (Some(0), true), (Some(0), true), (None, false)] { // write r6 to address 0
        send(&mut code, byte, hold);
    }
    code.push(0xEAFFFFFE); // stay here
    let place = code.len();
    for call in calls {
        code[call] = 0xEB000000 | (place - call - 2) as u32;
    }
    code.extend([
        0xE1C02AB0, // strh r2, [r0, #0xA0]
        0xE1C01AB2, // strh r1, [r0, #0xA2]
        0xE1D03AB0, // wait: ldrh r3, [r0, #0xA0]
        0xE3130080, // busy?
        0x1AFFFFFC, // then wait
        0xE1D01AB2, // ldrh r1, [r0, #0xA2]
        0xE12FFF1E, // back
    ]);
    code
}

fn game() -> Vec<u8> {
    let mut rom = vec![0u8; 0x20000];
    let mut put = |at: usize, words: &[u32]| words.iter().enumerate().for_each(|(i, word)| rom[at + i * 4..at + i * 4 + 4].copy_from_slice(&word.to_le_bytes()));
    put(0x20, &[0x8000, 0x02000020, 0x02000000, 0x400]); // main processor: place, start, memory, length
    put(0x30, &[0x9000, 0x02380000, 0x02380000, 0x200]); // the other one
    put(0x80, &[0x20000, 0x4000]);
    put(0x8000, &[0xE7FFDEFF; 4]); // so it looks like a readable copy
    put(0x8020, &program());
    put(0x9000, &[0xEAFFFFFE]);
    rom[..4].copy_from_slice(b"TEST");
    rom[0xC..0x12].copy_from_slice(b"ZZZZ00");
    rom[0x15C..0x15E].copy_from_slice(&0xCF56u16.to_le_bytes()); // a number the core wants to see
    let sum = rom[..0x15E].iter().fold(0xFFFFu16, |crc, byte| (0..8).fold(crc ^ *byte as u16, |crc, _| if crc & 1 == 1 { crc >> 1 ^ 0xA001 } else { crc >> 1 }));
    rom[0x15E..0x160].copy_from_slice(&sum.to_le_bytes());
    rom
}

#[test]
fn a_saved_game_survives_a_hard_end() {
    let core = root().join("vendor/melondsds_libretro.dll");
    if !core.exists() {
        return println!("SKIPPED: the core is missing");
    }
    let home = tempfile::tempdir().unwrap();
    let rom = home.path().join("card.nds");
    std::fs::write(&rom, game()).unwrap();
    assert!(is_game(&game()) && !is_encrypted(&game()));
    let saves = home.path().join("saves");
    let mut seen = Vec::new();
    for killed in [true, false, true] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_pocket-emulator")).arg(root().join("vendor")).arg(&rom).arg(&saves).arg("0")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let pipe = child.stdin.take();
        let mut out = child.stdout.take().unwrap();
        std::thread::spawn(move || while wire::read(&mut out).is_ok() {});
        std::thread::sleep(Duration::from_millis(if killed { 3000 } else { 1200 }));
        if killed {
            child.kill().unwrap();
        }
        drop(pipe);
        child.wait().unwrap();
        let file = std::fs::read_dir(&saves).unwrap().flatten().map(|file| file.path()).find(|path| path.extension().is_some_and(|end| end == "sav"));
        seen.push(std::fs::read(file.expect("a saved game")).unwrap()[0]);
    }
    assert_eq!(seen, [seen[0], seen[0].wrapping_add(1), seen[0].wrapping_add(2)]);
}

/// The card after three starts of a program, two of them killed. None: without the core
fn three_starts(id: &str, program: &[u8], home: &Path) -> Option<Vec<Vec<u8>>> {
    let console = CONSOLES.iter().find(|console| console.id == id).unwrap();
    if !root().join("vendor").join(console.core).exists() {
        println!("SKIPPED: the core is missing");
        return None;
    }
    let rom = home.join("Karte \u{e4}\u{426}").with_extension(id);
    std::fs::write(&rom, program).unwrap();
    let saves = home.join("saves");
    Some([true, false, true].map(|killed| {
        let mut player = Player::start(&rom, &saves);
        player.hear("loaded");
        player.watch(if killed { 3.5 } else { 1.5 });
        if killed {
            player.child.kill().unwrap();
            player.child.wait().unwrap();
        } else {
            assert_eq!(player.end(), 0);
        }
        let file = std::fs::read_dir(&saves).unwrap().flatten().map(|file| file.path()).find(|path| path.extension().is_some_and(|end| end == "sav"));
        std::fs::read(file.unwrap_or_else(|| panic!("{id}: no saved game"))).unwrap()
    }).into())
}

fn counts_on(name: &str, seen: &[Vec<u8>]) -> usize {
    let place = seen[0].iter().zip(&seen[1]).position(|(a, b)| a != b).unwrap_or_else(|| panic!("{name}: it starts from the beginning"));
    assert_eq!([1, 2].map(|i| seen[i][place].wrapping_sub(seen[0][place])), [1, 2], "{name}");
    place
}

/// The same for the other consoles
fn saves(id: &str) {
    let home = tempfile::tempdir().unwrap();
    let Some(seen) = three_starts(id, &small(id), home.path()) else { return };
    counts_on(id, &seen);
    if id == "gbc" {
        assert!(std::fs::read_dir(home.path().join("saves")).unwrap().flatten().any(|file| file.path().extension().is_some_and(|end| end == "rtc")), "the clock is lost");
    }
}

/// The core only learns the kind of the card when the game uses it.
#[test]
fn game_boy_advance_flash() {
    for (kind, at) in [("flash", 0), ("bank", 0x10000)] {
        let home = tempfile::tempdir().unwrap();
        let Some(seen) = three_starts("gba", &advance(kind), home.path()) else { return };
        assert_eq!(counts_on(kind, &seen), at);
    }
}

#[test]
fn game_boy_advance_eeprom() {
    let home = tempfile::tempdir().unwrap();
    let Some(seen) = three_starts("gba", &advance("eeprom"), home.path()) else { return };
    let zeros: Vec<u32> = seen.iter().map(|card| card[..8].iter().map(|byte| byte.count_zeros()).sum()).collect();
    assert_eq!(zeros, [1, 2, 3]);
}

macro_rules! cards {
    ($($test:ident: $id:literal;)*) => { $(#[test] fn $test() { saves($id) })* };
}

cards! { game_boy: "gb"; with_a_clock: "gbc"; game_boy_advance: "gba"; game_gear: "gg"; master_system: "sms"; nes: "nes"; mega_drive: "md"; pc_engine: "pce"; }

/// There is no free game to test with, so this checks picture and buttons of the PC Engine.
#[test]
fn pc_engine_shows_and_hears() {
    if !root().join("vendor/geargrafx_libretro.dll").exists() {
        return println!("SKIPPED: the core is missing");
    }
    let home = tempfile::tempdir().unwrap();
    let rom = home.path().join("small.pce");
    std::fs::write(&rom, small("pce")).unwrap();
    let mut player = Player::start(&rom, home.path());
    player.hear("loaded");
    let mut dot = |buttons: u16| {
        player.input(buttons, None);
        let last = player.watch(0.5).pop().expect("a picture");
        let (width, height, dots) = wire::picture(&last).unwrap();
        assert!(width >= 256 && height >= 192, "{width} x {height}");
        dots[(height / 2 * width + width / 2) * 4..][..3].to_vec()
    };
    let colors = [0, 1 << 8, 1 << 0, 1 << 2, 1 << 3].map(&mut dot);
    for (i, color) in colors.iter().enumerate() {
        assert!(!colors[..i].contains(color), "{colors:?}");
    }
}
