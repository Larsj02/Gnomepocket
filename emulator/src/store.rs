//! Saved games on the disk. Files are written next to the old one and then renamed, so a crash never leaves half a file.

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"GPS1";

/// A real DS game has the checksum of its head in the head.
pub fn is_game(rom: &[u8]) -> bool {
    rom.len() > 0x200 && crc16(&rom[..0x15E]) == u16::from_le_bytes([rom[0x15E], rom[0x15F]])
}

pub fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0xFFFF, |mut crc, byte| {
        crc ^= *byte as u16;
        for _ in 0..8 {
            crc = if crc & 1 == 1 { crc >> 1 ^ 0xA001 } else { crc >> 1 };
        }
        crc
    })
}

/// Is this an untouched copy of a card? It can only be played with files from a real DS. The core has the same rule,
/// but it only shows an error picture.
pub fn is_encrypted(rom: &[u8]) -> bool {
    const READABLE: u32 = 0xE7FFDEFF;
    let word = |at: usize| rom.get(at..at.saturating_add(4)).map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()));
    let start = word(0x20).unwrap_or(0) as usize;
    let homebrew = start < 0x4000 || rom.get(0xC..0x10) == Some(b"####");
    !homebrew && (word(start) != Some(READABLE) || word(start.saturating_add(0x10)) == Some(READABLE))
}

/// The files of one game. Two games with the same file name stay apart, because their heads differ.
pub struct Store {
    base: PathBuf,
}

impl Store {
    pub fn new(folder: &Path, rom: &Path, data: &[u8]) -> io::Result<Store> {
        fs::create_dir_all(folder)?;
        let head = data.iter().take(0x200).fold(0xCBF29CE484222325u64, |hash, byte| (hash ^ *byte as u64).wrapping_mul(0x100000001B3));
        let name = rom.file_stem().unwrap_or_default().to_string_lossy();
        Ok(Store { base: folder.join(format!("{name} {:08x}", head as u32)) })
    }

    fn file(&self, end: &str) -> PathBuf {
        let mut name = self.base.clone().into_os_string();
        name.push(end);
        name.into()
    }

    fn write(&self, end: &str, data: &[u8]) -> io::Result<()> {
        let new = self.file(&format!("{end}.new"));
        let mut file = fs::File::create(&new)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(new, self.file(end))
    }

    /// What the game itself saves, as on its card
    pub fn card(&self) -> Option<Vec<u8>> {
        fs::read(self.file(".sav")).ok()
    }

    pub fn write_card(&self, data: &[u8]) -> io::Result<()> {
        self.write(".sav", data)
    }

    /// The clock on the card
    pub fn clock(&self) -> Option<Vec<u8>> {
        fs::read(self.file(".rtc")).ok()
    }

    pub fn write_clock(&self, data: &[u8]) -> io::Result<()> {
        self.write(".rtc", data)
    }

    pub fn has_state(&self) -> bool {
        self.file(".state").exists()
    }

    /// The whole console at one moment. Only the same version of the core can read it again.
    pub fn write_state(&self, core: &str, data: &[u8]) -> io::Result<()> {
        let mut out = MAGIC.to_vec();
        out.push(core.len() as u8);
        out.extend(core.as_bytes());
        let mut packer = ZlibEncoder::new(out, Compression::fast());
        packer.write_all(data)?;
        self.write(".state", &packer.finish()?)
    }

    pub fn state(&self, core: &str) -> Result<Vec<u8>, &'static str> {
        let file = fs::read(self.file(".state")).map_err(|_| "no_state")?;
        let rest = file.strip_prefix(MAGIC).ok_or("damaged")?;
        let (length, rest) = rest.split_first().ok_or("damaged")?;
        let (version, packed) = rest.split_at_checked(*length as usize).ok_or("damaged")?;
        if version != core.as_bytes() {
            return Err("other_version");
        }
        let mut data = Vec::new();
        ZlibDecoder::new(packed).take(256 << 20).read_to_end(&mut data).map_err(|_| "damaged")?;
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_checked() {
        let home = tempfile::tempdir().unwrap();
        let store = Store::new(home.path(), Path::new("a/game.nds"), &[1; 0x200]).unwrap();
        assert_eq!(store.state("1"), Err("no_state"));
        store.write_state("1", &[5; 100000]).unwrap();
        assert_eq!(store.state("1").unwrap(), [5; 100000]);
        assert_eq!(store.state("2"), Err("other_version"));
        let file = store.file(".state");
        let data = fs::read(&file).unwrap();
        fs::write(&file, &data[..data.len() / 2]).unwrap();
        assert_eq!(store.state("1"), Err("damaged"));
        fs::write(&file, "x").unwrap();
        assert_eq!(store.state("1"), Err("damaged"));
    }

    #[test]
    fn games_with_the_same_name_stay_apart() {
        let home = tempfile::tempdir().unwrap();
        let one = Store::new(home.path(), Path::new("a/game.nds"), &[1; 0x200]).unwrap();
        // Players have files with these names. They must be found in every later version.
        assert_eq!(one.file(".sav").file_name().unwrap(), "game 96a88d25.sav");
        let two = Store::new(home.path(), Path::new("b/game.nds"), &[2; 0x200]).unwrap();
        one.write_card(b"one").unwrap();
        assert_eq!((one.card().as_deref(), two.card()), (Some(&b"one"[..]), None));
    }

    #[test]
    fn only_games_are_games() {
        assert!(!is_game(b"hello") && !is_game(&[0; 0x400]));
        let mut rom = vec![7; 0x400];
        let sum = crc16(&rom[..0x15E]);
        rom[0x15E..0x160].copy_from_slice(&sum.to_le_bytes());
        assert!(is_game(&rom));
        assert_eq!(crc16(b"123456789"), 0x4B37); // the known value of CRC-16/MODBUS
    }
}
