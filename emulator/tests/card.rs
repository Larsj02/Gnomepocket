//! What a game saves on its card must survive, even if the program is killed. The free games never save on the card,
//! so this test builds the smallest game that does: it adds one to the first byte each time it starts.

mod common;
use common::{root, Player};
use pocket_emulator::consoles::CONSOLES;
use pocket_emulator::store::{is_game, is_encrypted};
use pocket_emulator::wire;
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

/// The same for the other consoles: programs of a few bytes that add one to the first byte of the card.
fn small(console: &str) -> Vec<u8> {
    fn put(rom: &mut [u8], at: usize, bytes: &[u8]) {
        rom[at..at + bytes.len()].copy_from_slice(bytes);
    }
    let mut rom = vec![0u8; 0x20000];
    match console {
        "gb" | "gbc" => {
            rom.truncate(0x8000);
            put(&mut rom, 0x100, &[0x00, 0xC3, 0x50, 0x01, 0xCE, 0xED, 0x66, 0x66]); // jp $150, and what the core knows a game by
            // Allow the card, inc its first byte, forbid it again, stay
            put(&mut rom, 0x150, &[0x3E, 0x0A, 0xEA, 0, 0, 0xFA, 0, 0xA0, 0x3C, 0xEA, 0, 0xA0, 0xAF, 0xEA, 0, 0, 0x18, 0xFE]);
            put(&mut rom, 0x147, &[if console == "gb" { 0x03 } else { 0x10 }, 0, 2]); // with battery, the second one also has a clock
            rom[0x143] = if console == "gb" { 0 } else { 0x80 };
            rom[0x14D] = rom[0x134..0x14D].iter().fold(0u8, |sum, byte| sum.wrapping_sub(*byte).wrapping_sub(1));
        }
        "gba" => {
            put(&mut rom, 0, &0xEA00002Eu32.to_le_bytes()); // b 0xC0
            for (i, word) in [0xE3A0040Eu32, 0xE5D01000, 0xE2811001, 0xE5C01000, 0xEAFFFFFE].iter().enumerate() {
                put(&mut rom, 0xC0 + i * 4, &word.to_le_bytes());
            }
            put(&mut rom, 0x200, b"SRAM_V113");
            rom[0xB2] = 0x96;
            rom[0xBD] = rom[0xA0..0xBD].iter().fold(0u8, |sum, byte| sum.wrapping_sub(*byte)).wrapping_sub(0x19);
        }
        "gg" | "sms" => put(&mut rom, 0, &[0xF3, 0x3E, 0x08, 0x32, 0xFC, 0xFF, 0x21, 0x00, 0x80, 0x34, 0x18, 0xFE]),
        "nes" => {
            rom.truncate(16 + 0x4000 + 0x2000);
            put(&mut rom, 0, b"NES\x1A\x01\x01\x02"); // with battery
            put(&mut rom, 16, &[0xAD, 0x00, 0x60, 0x18, 0x69, 0x01, 0x8D, 0x00, 0x60, 0x4C, 0x09, 0xC0]);
            put(&mut rom, 16 + 0x3FFA, &[0x09, 0xC0, 0x00, 0xC0, 0x09, 0xC0]);
        }
        "md" => {
            put(&mut rom, 0, &[0x00, 0xFF, 0, 0, 0, 0, 0x02, 0]); // stack and start
            put(&mut rom, 0x100, b"SEGA MEGA DRIVE ");
            put(&mut rom, 0x1A4, &[0, 1, 0xFF, 0xFF]);
            put(&mut rom, 0x1B0, &[b'R', b'A', 0xF8, 0x20, 0, 0x20, 0, 1, 0, 0x20, 0xFF, 0xFF]);
            put(&mut rom, 0x200, &[0x10, 0x39, 0, 0x20, 0, 1, 0x52, 0, 0x13, 0xC0, 0, 0x20, 0, 1, 0x60, 0xFE]);
        }
        "pce" => {
            rom.truncate(0x2000);
            put(&mut rom, 0, &[
                0x78, 0xD4, 0xD8, 0xA2, 0xFF, 0x9A, // sei, csh, cld, stack
                0xA9, 0xFF, 0x53, 0x01, 0xA9, 0xF8, 0x53, 0x02, 0xA9, 0xF7, 0x53, 0x04, // registers at $0000, memory at $2000, card at $4000
                0xA9, 0x80, 0x8D, 0x07, 0x18, 0xAD, 0x00, 0x40, 0x1A, 0x8D, 0x00, 0x40, // open the card, add one
                // Again and again: the four buttons become the color of the empty screen. This is $E01E.
                0xA9, 0x01, 0x8D, 0x00, 0x10, 0xA9, 0x03, 0x8D, 0x00, 0x10, 0x9C, 0x00, 0x10, 0x48, 0x68, 0xAD, 0x00, 0x10, 0x29, 0x0F,
                0x9C, 0x02, 0x04, 0x9C, 0x03, 0x04, 0x8D, 0x04, 0x04, 0x9C, 0x05, 0x04, // color 0
                0x9C, 0x02, 0x04, 0xA2, 0x01, 0x8E, 0x03, 0x04, 0x8D, 0x04, 0x04, 0x9C, 0x05, 0x04, // and color 256
                0x4C, 0x1E, 0xE0,
            ]);
            put(&mut rom, 0x1FF6, &[0x00, 0xE0, 0x00, 0xE0, 0x00, 0xE0, 0x00, 0xE0, 0x00, 0xE0]);
        }
        _ => unreachable!(),
    }
    rom
}

fn saves(id: &str) {
    let console = CONSOLES.iter().find(|console| console.id == id).unwrap();
    if !root().join("vendor").join(console.core).exists() {
        return println!("SKIPPED: the core is missing");
    }
    let home = tempfile::tempdir().unwrap();
    let rom = home.path().join("Karte \u{e4}\u{426}").with_extension(id);
    std::fs::write(&rom, small(id)).unwrap();
    let saves = home.path().join("saves");
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for killed in [true, false, true] {
        let mut player = Player::start(&rom, &saves);
        player.hear("loaded");
        if killed {
            player.watch(2.5);
            player.child.kill().unwrap();
            player.child.wait().unwrap();
        } else {
            player.watch(0.5);
            assert_eq!(player.end(), 0);
        }
        let file = std::fs::read_dir(&saves).unwrap().flatten().map(|file| file.path()).find(|path| path.extension().is_some_and(|end| end == "sav"));
        seen.push(std::fs::read(file.unwrap_or_else(|| panic!("{id}: no saved game"))).unwrap());
    }
    let place = seen[0].iter().zip(&seen[1]).position(|(a, b)| a != b).unwrap_or_else(|| panic!("{id}: it starts from the beginning"));
    assert_eq!([1, 2].map(|i| seen[i][place].wrapping_sub(seen[0][place])), [1, 2], "{id}");
    if id == "gbc" {
        assert!(std::fs::read_dir(&saves).unwrap().flatten().any(|file| file.path().extension().is_some_and(|end| end == "rtc")), "the clock is lost");
    }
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
