//! Starts the program and talks to it like the app does.
#![allow(dead_code)]

use pocket_emulator::wire::{self, INPUT, PICTURE, TEXT};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

pub struct Player {
    pub child: Child,
    pipe: Option<ChildStdin>,
    news: Receiver<(u8, Vec<u8>)>,
}

impl Player {
    pub fn start(rom: &Path, saves: &Path) -> Player {
        Player::with(&root().join("vendor"), rom, saves)
    }

    /// `cores`: the folder with them
    pub fn with(cores: &Path, rom: &Path, saves: &Path) -> Player {
        let mut child = Command::new(env!("CARGO_BIN_EXE_pocket-emulator"))
            .arg(cores).arg(rom).arg(saves).arg("0")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let (send, news) = mpsc::channel();
        let mut out = child.stdout.take().unwrap();
        std::thread::spawn(move || while let Ok(part) = wire::read(&mut out) {
            if send.send(part).is_err() {
                return;
            }
        });
        Player { pipe: child.stdin.take(), child, news }
    }

    pub fn order(&mut self, text: Value) {
        wire::write_text(self.pipe.as_mut().unwrap(), &text).unwrap();
    }

    pub fn input(&mut self, buttons: u16, pen: Option<(u8, u8)>) {
        let [low, high] = buttons.to_le_bytes();
        let (x, y) = pen.unwrap_or_default();
        wire::write(self.pipe.as_mut().unwrap(), INPUT, &[low, high, pen.is_some() as u8, x, y]).unwrap();
    }

    /// The next message of this kind
    pub fn hear(&self, is: &str) -> Value {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let (kind, content) = self.news.recv_timeout(end.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("no {is}"));
            if kind == TEXT {
                let text: Value = serde_json::from_slice(&content).unwrap();
                if text["is"] == is {
                    return text;
                }
            }
        }
    }

    /// All pictures of the next seconds
    pub fn watch(&self, seconds: f32) -> Vec<Vec<u8>> {
        let end = Instant::now() + Duration::from_secs_f32(seconds);
        let mut all = Vec::new();
        while let Ok((kind, content)) = self.news.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if kind == PICTURE {
                all.push(content);
            }
        }
        all
    }

    pub fn end(mut self) -> i32 {
        drop(self.pipe.take());
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.code().unwrap();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("it stays behind")
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

pub fn different(one: &[u8], two: &[u8]) -> usize {
    one.chunks(4).zip(two.chunks(4)).filter(|(a, b)| a[..3] != b[..3]).count()
}
