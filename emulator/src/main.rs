//! pocket-emulator <folder with the cores> <game> <folder for saved games> <volume in percent>
//! Ends when stdin ends, so it never stays behind when the app is gone.
#![windows_subsystem = "windows"]

use pocket_emulator::consoles::Console;
use pocket_emulator::core::Core;
use pocket_emulator::sound::Sound;
use pocket_emulator::store::Store;
use pocket_emulator::wire::{self, INPUT, PICTURE, TEXT};
use serde_json::{json, Value};
use std::os::windows::io::AsHandle;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const SAVE_EVERY: Duration = Duration::from_secs(1);

type Input = (u16, Option<(u8, u8)>);

/// What is pressed now, and what was pressed since the last picture, so that no short press gets lost
#[derive(Default)]
struct Pressed {
    now: Input,
    since: Input,
}

impl Pressed {
    fn change(&mut self, (buttons, pen): Input) {
        self.now = (buttons, pen);
        self.since = (self.since.0 | buttons, pen.or(self.since.1));
    }

    fn take(&mut self) -> Input {
        let (buttons, pen) = std::mem::replace(&mut self.since, self.now);
        (buttons | self.now.0, self.now.1.or(pen))
    }
}

#[test]
fn a_short_press_counts() {
    let mut pressed = Pressed::default();
    pressed.change((1, Some((5, 6))));
    pressed.change((2, None));
    assert_eq!(pressed.take(), (3, Some((5, 6))));
    assert_eq!(pressed.take(), (2, None));
}

/// Writes in its own thread: a slow app must not slow down the game. Of the pictures only the newest counts.
#[derive(Clone, Default)]
struct Out(Arc<(Mutex<Waiting>, Condvar)>);

#[derive(Default)]
struct Waiting {
    texts: Vec<Value>,
    picture: Option<Vec<u8>>,
    writing: bool,
}

/// Our way to the app. Whatever a core prints goes nowhere, it would only be in the way there.
fn own_pipe() -> std::fs::File {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetStdHandle(which: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    let pipe = std::io::stdout().as_handle().try_clone_to_owned().expect("a pipe to the app");
    unsafe { SetStdHandle(-11i32 as u32, std::ptr::null_mut()) };
    pipe.into()
}

impl Out {
    fn start() -> Out {
        let out = Out::default();
        let own = out.clone();
        let mut pipe = own_pipe();
        std::thread::spawn(move || {
            let (waiting, news) = &*own.0;
            loop {
                let mut guard = waiting.lock().unwrap();
                guard.writing = false;
                news.notify_all();
                while guard.texts.is_empty() && guard.picture.is_none() {
                    guard = news.wait(guard).unwrap();
                }
                let (texts, picture) = (std::mem::take(&mut guard.texts), guard.picture.take());
                guard.writing = true;
                drop(guard);
                let texts = texts.iter().try_for_each(|text| wire::write_text(&mut pipe, text));
                if texts.and_then(|_| picture.map_or(Ok(()), |picture| wire::write(&mut pipe, PICTURE, &picture))).is_err() {
                    return; // the app is gone, stdin will tell
                }
            }
        });
        out
    }

    fn text(&self, text: Value) {
        self.0 .0.lock().unwrap().texts.push(text);
        self.0 .1.notify_all();
    }

    fn picture(&self, picture: Vec<u8>) {
        self.0 .0.lock().unwrap().picture = Some(picture);
        self.0 .1.notify_all();
    }

    /// Waits until everything is on its way, at most a second.
    fn finish(&self) {
        let guard = self.0 .0.lock().unwrap();
        let _ = self.0 .1.wait_timeout_while(guard, Duration::from_secs(1), |waiting| waiting.writing || !waiting.texts.is_empty());
    }
}

fn main() {
    let out = Out::start();
    if let Err(reason) = run(&out) {
        out.text(json!({"is": "failed", "what": "load", "why": reason}));
        out.finish();
        std::process::exit(1);
    }
    out.finish();
    std::process::exit(0); // without taking the core apart, that could only go wrong
}

fn fill(memory: &mut [u8], saved: &[u8]) {
    let length = memory.len().min(saved.len());
    memory[..length].copy_from_slice(&saved[..length]);
}

fn run(out: &Out) -> Result<(), String> {
    let words: Vec<String> = std::env::args().collect();
    let [_, cores, rom, folder, volume] = &words[..] else { return Err("wrong arguments".into()) };
    let (rom, folder) = (Path::new(rom), Path::new(folder));

    let input: Arc<Mutex<Pressed>> = Arc::default();
    let (send, commands) = mpsc::channel::<Value>();
    let shared = input.clone();
    std::thread::spawn(move || {
        let mut pipe = std::io::stdin().lock();
        while let Ok((kind, content)) = wire::read(&mut pipe) {
            match (kind, &content[..]) {
                (INPUT, [low, high, down, x, y]) => shared.lock().unwrap().change((u16::from_le_bytes([*low, *high]), (*down > 0).then_some((*x, (*y).min(191))))),
                (TEXT, text) => {
                    let _ = send.send(serde_json::from_slice(text).unwrap_or_default());
                }
                _ => {}
            }
        }
        // `send` ends here, and with it the game.
    });

    let data = std::fs::read(rom).map_err(|_| "unreadable")?;
    let console = Console::of(rom).ok_or("no_game")?;
    if let Some(problem) = console.problem(&data) {
        return Err(problem.into());
    }
    let core = Path::new(cores).join(console.core);
    if !core.exists() {
        return Err("no_emulator".into());
    }
    let store = Store::new(folder, rom, &data).map_err(|_| "no_place_to_save")?;
    let work = folder.join("core");
    let _ = std::fs::create_dir_all(&work);
    let game = Core::load(console, &core, rom, data, &work)?;
    if let Some(saved) = store.card() {
        fill(game.new_card(console.card), &saved);
    }
    if let Some(saved) = store.clock() {
        fill(game.clock(), &saved);
    }
    let sound = Sound::new(volume.parse().unwrap_or(100));
    out.text(json!({"is": "loaded", "state": store.has_state()}));

    let (mut card, mut clock) = (game.card().to_vec(), game.clock().to_vec());
    let mut save_card = |out: &Out| {
        let now = game.card();
        if !now.is_empty() && *now != card[..] {
            match store.write_card(now) {
                Ok(()) => card = now.to_vec(),
                Err(_) => out.text(json!({"is": "failed", "what": "card", "why": "disk"})),
            }
        }
        let now = game.clock();
        if *now != clock[..] && store.write_clock(now).is_ok() {
            clock = now.to_vec();
        }
    };
    let (mut every, mut rate) = (Duration::from_millis(16), 48000.0);
    let (mut paused, mut next, mut saved, mut told, mut frames) = (false, Instant::now(), Instant::now(), Instant::now(), 0);
    loop {
        // While the game is paused, wait for the next command here.
        let command = if paused { commands.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { commands.recv_timeout(Duration::ZERO) };
        let mut step = false;
        match command {
            Err(RecvTimeoutError::Disconnected) => {
                save_card(out);
                return Ok(());
            }
            Err(RecvTimeoutError::Timeout) => step = true,
            Ok(command) => match command["do"].as_str().unwrap_or_default() {
                "pause" => {
                    paused = true;
                    sound.pause();
                    save_card(out);
                }
                "resume" => (paused, next) = (false, Instant::now()),
                "reset" => {
                    game.reset();
                    step = paused;
                }
                "volume" => sound.volume(command["percent"].as_u64().unwrap_or(100) as u32),
                "save" => {
                    let done = game.state().is_some_and(|state| store.write_state(&game.version, &state).is_ok());
                    out.text(if done { json!({"is": "saved"}) } else { json!({"is": "failed", "what": "save", "why": "disk"}) });
                    next = Instant::now();
                }
                "restore" => {
                    let result = store.state(&game.version).and_then(|state| if game.restore(&state) { Ok(()) } else { Err("damaged") });
                    out.text(match result {
                        Ok(()) => json!({"is": "restored"}),
                        Err(why) => json!({"is": "failed", "what": "restore", "why": why}),
                    });
                    next = Instant::now();
                    step = paused && result.is_ok(); // one picture, so that something is to be seen
                }
                _ => {}
            },
        }
        if !step {
            continue;
        }
        let (buttons, pen) = input.lock().unwrap().take();
        game.run(buttons, pen);
        frames += 1;
        if let Some((fps, sound)) = game.rates() {
            (every, rate) = (Duration::from_secs_f64(1.0 / fps), sound);
        }
        if let Some(picture) = game.picture() {
            out.picture(picture);
        }
        let samples = game.sound();
        if paused {
            continue;
        }
        sound.play(&samples, rate);
        if saved.elapsed() > SAVE_EVERY {
            saved = Instant::now();
            save_card(out);
        }
        if told.elapsed() > Duration::from_secs(1) {
            let (device, gaps) = sound.stats();
            out.text(json!({"is": "stats", "fps": frames as f64 / told.elapsed().as_secs_f64(), "sound": device, "gaps": gaps}));
            (told, frames) = (Instant::now(), 0);
        }
        next += every;
        let now = Instant::now();
        if next + Duration::from_millis(100) < now {
            next = now; // too slow, or the PC was asleep: do not run after the lost time
        }
        std::thread::sleep(next.saturating_duration_since(now));
    }
}
