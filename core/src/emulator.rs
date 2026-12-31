//! Starts the emulator program for one game and watches it.

use pocket_emulator::wire::{self, INPUT, PICTURE, TEXT};
use serde_json::Value;
use std::io::{self, BufReader};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const NO_WINDOW: u32 = 0x08000000;
const PATIENCE: Duration = Duration::from_secs(4); // for saving at the end

pub enum News<'a> {
    Text(Value),
    /// Width, height and dots
    Picture(usize, usize, &'a [u8]),
    /// The program is gone. Nothing comes after this.
    End,
}

pub struct Emulator {
    child: Mutex<Child>,
    pipe: Mutex<Option<ChildStdin>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|broken| broken.into_inner())
}

impl Emulator {
    pub fn start(program: &Path, cores: &Path, rom: &Path, saves: &Path, volume: u32, news: impl Fn(News) + Send + 'static) -> io::Result<Emulator> {
        let mut child = Command::new(program).arg(cores).arg(rom).arg(saves).arg(volume.to_string())
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn()?;
        let mut out = BufReader::new(child.stdout.take().expect("stdout"));
        let pipe = Mutex::new(child.stdin.take());
        std::thread::spawn(move || {
            while let Ok((kind, content)) = wire::read(&mut out) {
                match kind {
                    PICTURE => if let Some((width, height, dots)) = wire::picture(&content) {
                        news(News::Picture(width, height, dots));
                    },
                    TEXT => news(News::Text(serde_json::from_slice(&content).unwrap_or_default())),
                    _ => {}
                }
            }
            news(News::End);
        });
        Ok(Emulator { child: Mutex::new(child), pipe })
    }

    fn send(&self, kind: u8, content: &[u8]) {
        if let Some(pipe) = lock(&self.pipe).as_mut() {
            let _ = wire::write(pipe, kind, content); // if it is gone, `News::End` tells
        }
    }

    pub fn order(&self, text: Value) {
        self.send(TEXT, text.to_string().as_bytes());
    }

    pub fn input(&self, buttons: u16, pen: Option<(u8, u8)>) {
        let [low, high] = buttons.to_le_bytes();
        let (x, y) = pen.unwrap_or_default();
        self.send(INPUT, &[low, high, pen.is_some() as u8, x, y]);
    }

    /// Only for tests: as if it crashed
    pub fn kill(&self) {
        let _ = lock(&self.child).kill();
    }
}

impl Drop for Emulator {
    /// The program saves and ends when its pipe closes.
    fn drop(&mut self) {
        drop(lock(&self.pipe).take());
        let (mut child, start) = (lock(&self.child), Instant::now());
        while start.elapsed() < PATIENCE {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}
