//! What goes over the pipes: kind (1 byte), length (4 bytes, little endian), content.

use serde_json::Value;
use std::io::{self, Read, Write};

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 384;

/// App to emulator: `{"do": "pause" | "resume" | "reset" | "save" | "restore" | "volume", ...}`
/// Emulator to app: `{"is": "loaded" | "failed" | "saved" | "restored" | "stats", ...}`
pub const TEXT: u8 = 1;
/// App to emulator: buttons (2, little endian, bits as in libretro), pen down (1), x (1), y (1)
pub const INPUT: u8 = 2;
/// Emulator to app: both screens, B, G, R, X
pub const PICTURE: u8 = 2;

const MOST: usize = 1 << 20;

pub fn write(to: &mut impl Write, kind: u8, content: &[u8]) -> io::Result<()> {
    to.write_all(&[kind])?;
    to.write_all(&(content.len() as u32).to_le_bytes())?;
    to.write_all(content)?;
    to.flush()
}

pub fn write_text(to: &mut impl Write, text: &Value) -> io::Result<()> {
    write(to, TEXT, text.to_string().as_bytes())
}

pub fn read(from: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
    let mut head = [0; 5];
    from.read_exact(&mut head)?;
    let length = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if length > MOST {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut content = vec![0; length];
    from.read_exact(&mut content)?;
    Ok((head[0], content))
}
