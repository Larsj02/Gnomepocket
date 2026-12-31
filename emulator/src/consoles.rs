//! Everything that differs between the consoles. What the device in the game looks like is in Consoles.lua of the addon.

use crate::store::{is_encrypted, is_game};
use std::path::Path;

/// `HEAD` bytes from the start of a file are enough to know a game.
pub const HEAD: usize = 0x201;

pub struct Console {
    /// The same in the addon
    pub id: &'static str,
    pub name: &'static str,
    /// Endings of the files
    pub ends: &'static [&'static str],
    pub core: &'static str,
    pub options: &'static [(&'static str, &'static str)],
    /// Our buttons that this console has, one bit for each as in libretro
    pub buttons: u16,
    /// Our button -> button of the core, where they differ
    pub moved: &'static [(u8, u8)],
    /// Dots that the device shows. None: the two screens of the DS
    pub screen: Option<(usize, usize)>,
    /// Size of the memory for saved games, if the core only tells it after the game has used it
    pub card: usize,
}

const PAD: u16 = 0b1_1111_1101; // B, Select, Start, the four directions, A
const NO_SELECT: u16 = PAD & !0b100;
const SHOULDERS: u16 = 0b1100_0000_0000;
const LANGUAGE: &str = "?"; // the one of Windows

const MGBA: &[(&str, &str)] = &[("mgba_use_bios", "OFF"), ("mgba_skip_bios", "ON"), ("mgba_sgb_borders", "OFF"), ("mgba_gb_model", "Autodetect")];

// Our build has none, see scripts/gearsystem. Games are told so and use the normal sound.
const NO_FM: &[(&str, &str)] = &[("gearsystem_ym2413", "Disabled")];

pub const CONSOLES: [Console; 9] = [
    Console {
        id: "ds", name: "Nintendo DS", ends: &["nds"], core: "melondsds_libretro.dll", buttons: 0xFFF, moved: &[], screen: None, card: 0,
        options: &[
            ("melonds_console_mode", "ds"), ("melonds_sysfile_mode", "builtin"), ("melonds_boot_mode", "direct"),
            ("melonds_render_mode", "software"), ("melonds_threaded_renderer", "enabled"), ("melonds_jit_enable", "enabled"),
            ("melonds_number_of_screen_layouts", "1"), ("melonds_screen_layout1", "top-bottom"), ("melonds_screen_gap", "0"),
            ("melonds_show_cursor", "disabled"), ("melonds_touch_mode", "auto"), ("melonds_homebrew_sdcard", "enabled"),
            ("melonds_homebrew_sync_sdcard_to_host", "enabled"), ("melonds_homebrew_readonly", "disabled"),
            ("melonds_firmware_language", LANGUAGE),
        ],
    },
    Console { id: "gb", name: "Game Boy", ends: &["gb"], core: "mgba_libretro.dll", options: MGBA, buttons: PAD, moved: &[], screen: Some((160, 144)), card: 0 },
    Console { id: "gbc", name: "Game Boy Color", ends: &["gbc"], core: "mgba_libretro.dll", options: MGBA, buttons: PAD, moved: &[], screen: Some((160, 144)), card: 0 },
    Console { id: "gba", name: "Game Boy Advance", ends: &["gba"], core: "mgba_libretro.dll", options: MGBA, buttons: PAD | SHOULDERS, moved: &[], screen: Some((240, 160)), card: 0 },
    Console { id: "gg", name: "Game Gear", ends: &["gg"], core: "gearsystem_libretro.dll", options: NO_FM, buttons: NO_SELECT, moved: &[], screen: Some((160, 144)), card: 0 },
    Console { id: "sms", name: "Master System", ends: &["sms"], core: "gearsystem_libretro.dll", options: NO_FM, buttons: NO_SELECT, moved: &[], screen: Some((256, 192)), card: 0 },
    Console {
        id: "nes", name: "NES", ends: &["nes"], core: "mesen_libretro.dll", buttons: PAD, moved: &[], screen: Some((256, 240)), card: 0,
        // Without this, A would be on B and B on Y.
        options: &[("mesen_shift_buttons_clockwise", "disabled"), ("mesen_hdpacks", "disabled"), ("mesen_ntsc_filter", "Disabled")],
    },
    Console {
        id: "md", name: "Mega Drive", ends: &["md", "gen"], core: "blastem_libretro.dll", options: &[], buttons: 0xFFF, screen: Some((320, 240)), card: 0,
        // A B C are our lower row Y B A, X Y Z the upper one L X R. The core has A B C on B A R, and X Y Z on Y X L.
        moved: &[(1, 0), (0, 8), (8, 11), (10, 1), (11, 10)],
    },
    Console { id: "pce", name: "PC Engine", ends: &["pce"], core: "geargrafx_libretro.dll", options: &[("geargrafx_backup_ram", "Enabled")], buttons: PAD, moved: &[], screen: Some((352, 240)), card: 0x800 },
];

/// Games ask the DS for its language.
pub fn language() -> &'static str {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
        0x07 => "de",
        0x0A => "es",
        0x0C => "fr",
        0x10 => "it",
        0x11 => "ja",
        _ => "en",
    }
}

impl Console {
    /// The console for this file, by its ending
    pub fn of(path: &Path) -> Option<&'static Console> {
        let end = path.extension()?.to_str()?.to_lowercase();
        CONSOLES.iter().find(|console| console.ends.contains(&end.as_str()))
    }

    /// `head`: at least `HEAD` bytes of the file if it has so many, `length`: of the whole file
    pub fn is_game(&self, head: &[u8], length: u64) -> bool {
        const SMALLEST: u64 = 0x2000; // some Sega and PC Engine games have nothing else that all of them share
        if head.len() < HEAD {
            return false;
        }
        match self.id {
            "ds" => is_game(head),
            "gb" | "gbc" => head[0x134..0x14D].iter().fold(0u8, |sum, byte| sum.wrapping_sub(*byte).wrapping_sub(1)) == head[0x14D] && length >= 0x8000,
            "gba" => head[0xB2] == 0x96 && head[0xA0..0xBD].iter().fold(0u8, |sum, byte| sum.wrapping_sub(*byte)).wrapping_sub(0x19) == head[0xBD],
            "nes" => {
                let trainer = if head[6] & 4 > 0 { 512 } else { 0 };
                // The newer format has further bits for the size, those are the core's business.
                head.starts_with(b"NES\x1A") && length >= 16 + trainer + head[4] as u64 * 0x4000 + if head[7] & 0xC == 8 { 0 } else { head[5] as u64 * 0x2000 }
            }
            "md" => head[0x100..0x105].windows(4).any(|word| word == b"SEGA"),
            _ => length >= SMALLEST,
        }
    }

    /// Why this game can't be played, or nothing
    pub fn problem(&self, rom: &[u8]) -> Option<&'static str> {
        if !self.is_game(rom, rom.len() as u64) {
            return Some("no_game");
        }
        (self.id == "ds" && is_encrypted(rom)).then_some("encrypted")
    }

    /// What the core gets to know when these buttons are pressed
    pub fn pressed(&self, buttons: u16) -> u16 {
        let buttons = buttons & self.buttons;
        let stay = self.moved.iter().fold(buttons, |all, (from, _)| all & !(1 << from));
        self.moved.iter().filter(|(from, _)| buttons >> from & 1 == 1).fold(stay, |all, (_, to)| all | 1 << to)
    }

    pub fn option(&self, key: &str) -> Option<&'static str> {
        let (_, value) = self.options.iter().find(|(known, _)| *known == key)?;
        Some(if *value == LANGUAGE { language() } else { value })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console(id: &str) -> &'static Console {
        CONSOLES.iter().find(|console| console.id == id).unwrap()
    }

    #[test]
    fn the_ending_tells_the_console() {
        let id = |name: &str| Console::of(Path::new(name)).map(|console| console.id);
        assert_eq!((id("a.NDS"), id("a.b.gen"), id("x/a.Gb")), (Some("ds"), Some("md"), Some("gb")));
        assert_eq!((id("a.bin"), id("a.fds"), id("gba")), (None, None, None));
    }

    #[test]
    fn buttons_lie_where_the_player_expects_them() {
        let press = |id: &str, button: u16| console(id).pressed(1 << button);
        // Y B A of the lower row are A B C.
        assert_eq!([1, 0, 8].map(|button| press("md", button)), [1 << 0, 1 << 8, 1 << 11]);
        assert_eq!([10, 9, 11].map(|button| press("md", button)), [1 << 1, 1 << 9, 1 << 10]);
        assert_eq!(console("md").pressed(0xFFF), 0xFFF);
        assert_eq!((press("nes", 8), press("nes", 1), press("sms", 2)), (1 << 8, 0, 0));
        assert_eq!(console("ds").pressed(0xFFF), 0xFFF);
    }

    #[test]
    fn only_games_are_games() {
        for console in &CONSOLES {
            assert!(!console.is_game(b"hello", 5), "{}", console.id);
        }
        let mut nes = vec![0; 0x201];
        nes[..6].copy_from_slice(b"NES\x1A\x01\x01");
        assert!(console("nes").is_game(&nes, 24592) && !console("nes").is_game(&nes, 20000), "cut off");
        assert!(!console("gb").is_game(&[0; 0x201], 0x8000) && !console("gba").is_game(&[0; 0x201], 0x8000) && !console("md").is_game(&[0; 0x201], 0x8000));
    }
}
