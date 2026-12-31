//! Short texts as a picture, for moments in which the game has no other way to hear from us.

use font8x8::{UnicodeFonts, BASIC_FONTS, LATIN_FONTS};
use pocket_emulator::consoles::Console;

const LINE: usize = 14;

/// White letters on a dark ground, in the middle of the screen, on the DS of the upper one. Returns width, height and dots.
pub fn draw(console: &Console, text: &str) -> (usize, usize, Vec<u8>) {
    let (width, height) = console.screen.unwrap_or((256, 384));
    let room = if console.screen.is_some() { height } else { height / 2 };
    let mut picture = [0x1C, 0x18, 0x16, 0].repeat(width * height);
    let lines = wrap(text, width / 8 - 2);
    let top = (room - (lines.len() * LINE).min(room)) / 2;
    for (row, line) in lines.iter().enumerate() {
        let left = (width - line.chars().count() * 8) / 2;
        for (column, letter) in line.chars().enumerate() {
            let shape = BASIC_FONTS.get(letter).or_else(|| LATIN_FONTS.get(letter)).unwrap_or_default();
            for (y, bits) in shape.iter().enumerate() {
                for x in (0..8).filter(|x| bits >> x & 1 == 1) {
                    let at = ((top + row * LINE + y) * width + left + column * 8 + x) * 4;
                    if let Some(dot) = picture.get_mut(at..at + 3) {
                        dot.fill(230);
                    }
                }
            }
        }
    }
    (width, height, picture)
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.lines() {
        let mut line = String::new();
        for word in part.split(' ') {
            let word: String = word.chars().take(width).collect();
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&word);
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use pocket_emulator::consoles::CONSOLES;

    #[test]
    fn letters_appear() {
        for console in &CONSOLES {
            let (width, height, empty) = draw(console, "");
            let (_, _, text) = draw(console, "Das Spiel ist abgestürzt.\n\nWähle es in der Liste neu aus.");
            assert_eq!((empty.len(), text.len()), (width * height * 4, width * height * 4));
            let dots = text.iter().zip(&empty).filter(|(a, b)| a != b).count() / 3;
            assert!((300..3000).contains(&dots), "{dots}");
            draw(console, &"wort ".repeat(3000)); // too long, but no crash
        }
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    }
}
