//! Brings the picture of a console into the files that the game reads. All consoles share the same files.

use crate::HINGE;
use pocket_emulator::consoles::Console;

/// Size of the picture in the files: both screens of the DS and the hinge between them
pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 384 + HINGE;

/// Dots of the picture, B, G, R, X, or None if its size makes no sense.
/// A console with one screen has its picture lying on its side, x and y swapped, because it can be wider than the files.
/// It starts in the upper left corner, and the addon knows its size from `Console::screen`.
pub fn lay(console: &Console, width: usize, height: usize, dots: &[u8]) -> Option<Vec<u8>> {
    let Some((wide, high)) = console.screen else {
        let (upper, lower) = dots.split_at(dots.len() / 2);
        return ((width, height) == (WIDTH, HEIGHT - HINGE)).then(|| [upper, &[0; WIDTH * HINGE * 4], lower].concat());
    };
    if width == 0 || height == 0 || dots.len() != width * height * 4 {
        return None;
    }
    // Some games change the number of dots in a line. On a television the picture stays as wide as before.
    let across = shares(width, wide);
    // Fewer lines leave a dark edge above and below, more must become fewer.
    let down = if height > high { shares(height, high) } else { (0..height).map(|y| vec![(y, 256)]).collect() };
    let top = (high - down.len()) / 2;
    let mut out = vec![0; WIDTH * HEIGHT * 4];
    for (y, rows) in down.iter().enumerate() {
        for (x, columns) in across.iter().enumerate() {
            let to = (x * WIDTH + top + y) * 4;
            if let ([(row, _)], [(column, _)]) = (&rows[..], &columns[..]) {
                out[to..to + 3].copy_from_slice(&dots[(row * width + column) * 4..][..3]);
                continue;
            }
            for color in 0..3 {
                let sum: u32 = rows.iter().flat_map(|(row, much)| columns.iter().map(move |(column, part)| dots[(row * width + column) * 4 + color] as u32 * much * part)).sum();
                out[to + color] = (sum >> 16) as u8;
            }
        }
    }
    Some(out)
}

/// For each of `to` dots: which of the `from` dots lie there, and how much of it they cover, together 256
fn shares(from: usize, to: usize) -> Vec<Vec<(usize, u32)>> {
    (0..to).map(|i| {
        let (start, end) = (i * from, (i + 1) * from); // in parts of a dot, `to` parts are one
        let mut left = 256;
        let mut all: Vec<_> = (start / to..end.div_ceil(to)).map(|dot| {
            let part = ((end.min((dot + 1) * to) - start.max(dot * to)) * 256 / from) as u32;
            left -= part;
            (dot, part)
        }).collect();
        all[0].1 += left;
        all.retain(|(_, part)| *part > 0);
        all
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pocket_emulator::consoles::CONSOLES;

    fn console(id: &str) -> &'static Console {
        CONSOLES.iter().find(|console| console.id == id).unwrap()
    }

    /// Each dot tells its place.
    fn dots(width: usize, height: usize) -> Vec<u8> {
        (0..height).flat_map(|y| (0..width).flat_map(move |x| [(x / 2) as u8, y as u8, 200, 0])).collect()
    }

    #[test]
    fn everything_fits_into_the_files() {
        for (wide, high) in CONSOLES.iter().filter_map(|console| console.screen) {
            assert!(high <= WIDTH && wide <= HEIGHT);
        }
    }

    #[test]
    fn a_picture_lies_on_its_side() {
        let out = lay(console("gba"), 240, 160, &dots(240, 160)).unwrap();
        let at = |x: usize, y: usize| &out[(x * WIDTH + y) * 4..][..3];
        assert_eq!((at(0, 0), at(239, 0), at(100, 159)), (&[0, 0, 200][..], &[119, 0, 200][..], &[50, 159, 200][..]));
        assert_eq!(at(0, 160), [0, 0, 0]);
        assert_eq!(out.len(), WIDTH * HEIGHT * 4);
    }

    #[test]
    fn other_sizes_are_made_to_fit() {
        // 224 lines in the middle of 240
        let out = lay(console("md"), 320, 224, &dots(320, 224)).unwrap();
        let at = |out: &[u8], x: usize, y: usize| out[(x * WIDTH + y) * 4..][..3].to_vec();
        assert_eq!((at(&out, 319, 7), at(&out, 319, 8), at(&out, 0, 231), at(&out, 0, 232)), (vec![0; 3], vec![159, 0, 200], vec![0, 223, 200], vec![0; 3]));
        // Narrow and very wide pictures fill the same width, nothing is cut off.
        for width in [256, 512, 341] {
            let out = lay(console("pce"), width, 240, &dots(width, 240)).unwrap();
            let last = at(&out, 351, 239);
            assert!(at(&out, 0, 0)[2] == 200 && last[2] == 200 && last[1] == 239 && last[0].abs_diff(((width - 1) / 2) as u8) <= 1, "{width}: {last:?}");
        }
        // Twice as many lines
        let out = lay(console("md"), 320, 448, &[90, 90, 90, 0].repeat(320 * 448)).unwrap();
        assert_eq!((at(&out, 0, 0), at(&out, 319, 239)), (vec![90; 3], vec![90; 3]));
        assert!(lay(console("ds"), 256, 192, &dots(256, 192)).is_none());
    }
}
