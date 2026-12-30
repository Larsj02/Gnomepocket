//! Short texts as a picture, for moments in which the game has no other way to hear from us.

use font8x8::{UnicodeFonts, BASIC_FONTS, LATIN_FONTS};
use pocket_emulator::wire::{HEIGHT, WIDTH};

const LINE: usize = 14;

/// White letters on a dark ground, in the middle of the upper screen
pub fn draw(text: &str) -> Vec<u8> {
    let mut picture = [0x1C, 0x18, 0x16, 0].repeat(WIDTH * HEIGHT);
    let lines = wrap(text, WIDTH / 8 - 2);
    let top = (HEIGHT / 2 - (lines.len() * LINE).min(HEIGHT / 2)) / 2;
    for (row, line) in lines.iter().enumerate() {
        let left = (WIDTH - line.chars().count() * 8) / 2;
        for (column, letter) in line.chars().enumerate() {
            let shape = BASIC_FONTS.get(letter).or_else(|| LATIN_FONTS.get(letter)).unwrap_or_default();
            for (y, bits) in shape.iter().enumerate() {
                for x in (0..8).filter(|x| bits >> x & 1 == 1) {
                    let at = ((top + row * LINE + y) * WIDTH + left + column * 8 + x) * 4;
                    if let Some(dot) = picture.get_mut(at..at + 3) {
                        dot.fill(230);
                    }
                }
            }
        }
    }
    picture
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

    #[test]
    fn letters_appear() {
        let empty = draw("");
        let text = draw("Das Spiel ist abgestürzt.\nWähle es neu aus.");
        assert_eq!((empty.len(), text.len()), (WIDTH * HEIGHT * 4, WIDTH * HEIGHT * 4));
        let dots = text.iter().zip(&empty).filter(|(a, b)| a != b).count() / 3;
        assert!((300..3000).contains(&dots), "{dots}");
        draw(&"wort ".repeat(3000)); // too long, but no crash
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    }
}
