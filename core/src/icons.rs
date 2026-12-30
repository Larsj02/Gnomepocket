//! The small pictures of the games, as sheets that the addon cuts apart.
//! The game reads a file only once, so a changed sheet goes into the next file. WoW must know the files from its start.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const SIDE: usize = 32; // of one icon
pub const ROW: usize = 8; // icons in a row and rows on a sheet, also in the addon
pub const SHEET: usize = ROW * ROW;
const FILES: usize = 32;

/// B, G, R, A, top row first
pub type Icon = Vec<u8>;

fn file(folder: &Path, i: usize) -> PathBuf {
    folder.join(format!("i{:02}.tga", i + 1))
}

fn head(side: usize) -> Vec<u8> {
    let side = (side as u16).to_le_bytes();
    vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, side[0], side[1], side[0], side[1], 32, 8]
}

pub fn setup(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let mut empty = head(1);
    empty.extend([0; 4]);
    (0..FILES).filter(|i| !file(folder, *i).exists()).try_for_each(|i| fs::write(file(folder, i), &empty))
}

fn sheet(icons: &[Option<&Icon>]) -> Vec<u8> {
    let side = SIDE * ROW;
    let mut out = head(side);
    let start = out.len();
    out.resize(start + side * side * 4, 0);
    for (i, icon) in icons.iter().enumerate() {
        let Some(icon) = icon else { continue };
        for (y, line) in icon.chunks_exact(SIDE * 4).enumerate() {
            let row = side - 1 - (i / ROW * SIDE + y); // the format starts at the bottom
            let at = start + (row * side + i % ROW * SIDE) * 4;
            out[at..at + line.len()].copy_from_slice(line);
        }
    }
    out
}

/// Brings these icons into the game and returns the names of the files, each with up to 64 icons.
pub fn show(folder: &Path, icons: &[Option<&Icon>]) -> io::Result<Vec<String>> {
    let found = |i: usize| fs::metadata(file(folder, i)).ok().filter(|data| data.len() > 100);
    let time = |i: usize| found(i).and_then(|data| data.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
    let mut next = (0..FILES).filter(|i| found(*i).is_some()).max_by_key(|i| time(*i)).map_or(0, |last| (last + 1) % FILES);
    icons.chunks(SHEET).map(|icons| {
        let new = sheet(icons);
        let same = |i: &usize| found(*i).is_some_and(|data| data.len() == new.len() as u64) && fs::read(file(folder, *i)).is_ok_and(|old| old == new);
        let place = match (0..FILES).find(same) {
            Some(place) => place,
            None => {
                fs::write(file(folder, next), &new)?;
                next = (next + 1) % FILES;
                (next + FILES - 1) % FILES
            }
        };
        Ok(format!("i{:02}.tga", place + 1))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_sheet_gets_a_new_file() {
        let home = tempfile::tempdir().unwrap();
        setup(home.path()).unwrap();
        let (red, blue) = ([0, 0, 255, 255].repeat(SIDE * SIDE), [255, 0, 0, 255].repeat(SIDE * SIDE));
        assert_eq!(show(home.path(), &[]).unwrap(), Vec::<String>::new());
        assert_eq!(show(home.path(), &[Some(&red), None]).unwrap(), ["i01.tga"]);
        assert_eq!(show(home.path(), &[Some(&red), None]).unwrap(), ["i01.tga"]);
        assert_eq!(show(home.path(), &[Some(&red), None, Some(&blue)]).unwrap(), ["i02.tga"]);
        setup(home.path()).unwrap(); // the next start changes nothing
        assert_eq!(show(home.path(), &[Some(&red), None]).unwrap(), ["i01.tga"]);
        let many = vec![Some(&blue); SHEET + 1];
        assert_eq!(show(home.path(), &many).unwrap(), ["i03.tga", "i04.tga"]);
        let data = fs::read(home.path().join("i02.tga")).unwrap();
        let dot = |x: usize, y: usize| &data[18 + ((255 - y) * 256 + x) * 4..][..4];
        assert_eq!((dot(0, 0), dot(31, 31), dot(32, 0), dot(64, 5)), (&red[..4], &red[..4], &[0u8; 4][..], &blue[..4]));
        for i in 0..100u8 { // around the ring
            show(home.path(), &[Some(&[i, 1, 2, 255].repeat(SIDE * SIDE))]).unwrap();
        }
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), FILES);
    }
}
