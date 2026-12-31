//! An emulator, loaded as a libretro core. Everything here must happen in one thread.

use crate::consoles::Console;
use std::ffi::{c_char, c_uint, c_void, CStr, CString};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

const LARGEST: usize = 1 << 20; // dots of a picture

/// The game with everything a core may want to know. Some can't open files with foreign letters in their path, they take the content from here.
#[repr(C)]
struct GameInfoExt {
    path: *const c_char,
    archive: [*const c_char; 2],
    folder: *const c_char,
    name: *const c_char,
    end: *const c_char,
    meta: *const c_char,
    data: *const c_void,
    size: usize,
    in_archive: bool,
    stays: bool,
}

unsafe impl Send for GameInfoExt {} // it points to things that `Core::load` keeps

/// What the callbacks of the core read and write
struct Host {
    console: &'static Console,
    options: Vec<(CString, CString)>,
    folder: CString,
    format: i32,
    game: Option<GameInfoExt>, // only while it is loaded
    rates: Option<(f64, f64)>, // new ones for pictures and sound
    picture: Vec<u8>, // as it goes over the pipe
    new: bool,
    sound: Vec<i16>,
    buttons: u16,
    pen: Option<(u8, u8)>,
}

static HOST: Mutex<Option<Host>> = Mutex::new(None);

fn host() -> MutexGuard<'static, Option<Host>> {
    HOST.lock().unwrap_or_else(|broken| broken.into_inner())
}

#[repr(C)]
struct Variable {
    key: *const c_char,
    value: *const c_char,
}

#[repr(C)]
struct GameInfo {
    path: *const c_char,
    data: *const c_void,
    size: usize,
    meta: *const c_char,
}

#[repr(C)]
struct SystemInfo {
    name: *const c_char,
    version: *const c_char,
    extensions: *const c_char,
    full_path: bool,
    no_extract: bool,
}

#[repr(C)]
#[derive(Default)]
struct AvInfo {
    size: [c_uint; 4],
    ratio: f32,
    fps: f64,
    rate: f64,
}

unsafe extern "C" fn environment(command: c_uint, data: *mut c_void) -> bool {
    let mut guard = host();
    let Some(host) = guard.as_mut() else { return false };
    match command & 0xFFFF {
        3 => *data.cast::<bool>() = true, // can repeat a picture
        9 | 30 | 31 => *data.cast::<*const c_char>() = host.folder.as_ptr(), // folders for system, assets and saves
        10 => host.format = *data.cast::<i32>(),
        15 => {
            let variable = &mut *data.cast::<Variable>();
            let key = CStr::from_ptr(variable.key);
            let Some((_, value)) = host.options.iter().find(|(known, _)| known.as_c_str() == key) else { return false };
            variable.value = value.as_ptr();
        }
        17 => *data.cast::<bool>() = false, // options never change
        32 => {
            let info = &*data.cast::<AvInfo>();
            host.rates = Some((info.fps, info.rate));
        }
        66 => {
            let Some(game) = &host.game else { return false };
            *data.cast::<*const GameInfoExt>() = game;
        }
        52 => *data.cast::<c_uint>() = 2,
        11 | 13 | 16 | 18 | 35 | 37 | 53 | 54 | 55 | 67 | 68 | 69 | 70 => {}
        _ => return false,
    }
    true
}

/// One line of the core as B, G, R, X
fn line(from: &[u8], format: i32, to: &mut Vec<u8>) {
    let wide = |value: u16, bits: u32| ((value & ((1 << bits) - 1)) as u32 * 255 / ((1 << bits) - 1)) as u8;
    match format {
        1 => to.extend_from_slice(from), // XRGB8888
        _ => to.extend(from.chunks_exact(2).flat_map(|two| {
            let dot = u16::from_le_bytes([two[0], two[1]]);
            if format == 2 { [wide(dot, 5), wide(dot >> 5, 6), wide(dot >> 11, 5), 0] } // RGB565
            else { [wide(dot, 5), wide(dot >> 5, 5), wide(dot >> 10, 5), 0] } // 0RGB1555
        })),
    }
}

unsafe extern "C" fn video(data: *const c_void, width: c_uint, height: c_uint, pitch: usize) {
    let (width, height) = (width as usize, height as usize);
    if data.is_null() || width == 0 || height == 0 || width.saturating_mul(height) > LARGEST {
        return;
    }
    if let Some(host) = host().as_mut() {
        host.picture.clear();
        host.picture.extend((width as u16).to_le_bytes());
        host.picture.extend((height as u16).to_le_bytes());
        let size = if host.format == 1 { 4 } else { 2 };
        for y in 0..height {
            line(std::slice::from_raw_parts(data.cast::<u8>().add(y * pitch), width * size), host.format, &mut host.picture);
        }
        host.new = true;
    }
}

#[test]
fn all_formats_become_the_same() {
    let dots = |from: &[u8], format| {
        let mut to = Vec::new();
        line(from, format, &mut to);
        to
    };
    assert_eq!(dots(&0xF800u16.to_le_bytes(), 2), [0, 0, 255, 0]); // red
    assert_eq!(dots(&0x07E0u16.to_le_bytes(), 2), [0, 255, 0, 0]);
    assert_eq!(dots(&0x7C00u16.to_le_bytes(), 0), [0, 0, 255, 0]);
    assert_eq!(dots(&0x001Fu16.to_le_bytes(), 0), [255, 0, 0, 0]);
    assert_eq!(dots(&[1, 2, 3, 0], 1), [1, 2, 3, 0]);
}

unsafe extern "C" fn sample(left: i16, right: i16) {
    if let Some(host) = host().as_mut() {
        host.sound.extend([left, right]);
    }
}

unsafe extern "C" fn samples(data: *const i16, frames: usize) -> usize {
    if let Some(host) = host().as_mut() {
        host.sound.extend_from_slice(std::slice::from_raw_parts(data, frames * 2));
    }
    frames
}

unsafe extern "C" fn poll() {}

unsafe extern "C" fn input(port: c_uint, device: c_uint, _: c_uint, id: c_uint) -> i16 {
    const JOYPAD: c_uint = 1;
    const POINTER: c_uint = 6;
    let guard = host();
    let Some(host) = guard.as_ref().filter(|_| port == 0) else { return 0 };
    const DS: (f32, f32) = (256.0, 384.0);
    let pen = host.pen.filter(|_| host.console.screen.is_none());
    match (device & 0xFF, id, pen) {
        (JOYPAD, 256, _) => host.buttons as i16,
        (JOYPAD, id, _) if id < 16 => (host.buttons >> id & 1) as i16,
        // The pointer goes from -32767 to 32767 over the whole picture, the pen only over the lower half.
        (POINTER, 0, Some((x, _))) => ((x as f32 + 0.5) / DS.0 * 65534.0 - 32767.0) as i16,
        (POINTER, 1, Some((_, y))) => ((y as f32 + 192.5) / DS.1 * 65534.0 - 32767.0) as i16,
        (POINTER, 2 | 3, Some(_)) => 1, // pressed, and one finger
        _ => 0,
    }
}

pub struct Core {
    library: libloading::Library,
    _rom: Vec<u8>, // the core reads from it
    pub version: String,
}

macro_rules! call {
    ($self:expr, $name:literal, fn($($kind:ty),*) $(-> $out:ty)?, $($value:expr),*) => {
        unsafe { $self.get::<unsafe extern "C" fn($($kind),*) $(-> $out)?>($name).expect("a libretro core")($($value),*) }
    };
}

impl Core {
    /// `folder` is where the core may put its own files.
    pub fn load(console: &'static Console, file: &Path, path: &Path, rom: Vec<u8>, folder: &Path) -> Result<Core, String> {
        let text = |text: &str| CString::new(text).map_err(|_| "a strange path".to_string());
        *host() = Some(Host {
            console, folder: text(&folder.to_string_lossy())?, format: 0, game: None, rates: None,
            options: console.options.iter().map(|(key, _)| (CString::new(*key).unwrap(), CString::new(console.option(key).unwrap()).unwrap())).collect(),
            picture: Vec::new(), new: false, sound: Vec::new(), buttons: 0, pen: None,
        });
        let library = unsafe { libloading::Library::new(file) }.map_err(|problem| format!("core: {problem}"))?;
        call!(library, b"retro_set_environment", fn(unsafe extern "C" fn(c_uint, *mut c_void) -> bool), environment);
        call!(library, b"retro_init", fn(),); // Mesen needs it before the others
        call!(library, b"retro_set_video_refresh", fn(unsafe extern "C" fn(*const c_void, c_uint, c_uint, usize)), video);
        call!(library, b"retro_set_audio_sample", fn(unsafe extern "C" fn(i16, i16)), sample);
        call!(library, b"retro_set_audio_sample_batch", fn(unsafe extern "C" fn(*const i16, usize) -> usize), samples);
        call!(library, b"retro_set_input_poll", fn(unsafe extern "C" fn()), poll);
        call!(library, b"retro_set_input_state", fn(unsafe extern "C" fn(c_uint, c_uint, c_uint, c_uint) -> i16), input);
        let mut system: SystemInfo = unsafe { std::mem::zeroed() };
        call!(library, b"retro_get_system_info", fn(*mut SystemInfo), &mut system);
        let version = unsafe { CStr::from_ptr(system.version) }.to_string_lossy().into_owned();
        let part = |part: Option<&std::ffi::OsStr>| text(&part.unwrap_or_default().to_string_lossy());
        let (parent, name, end) = (part(path.parent().map(Path::as_os_str))?, part(path.file_stem())?, text(&part(path.extension())?.to_string_lossy().to_lowercase())?);
        let path = text(&path.to_string_lossy())?;
        let game = GameInfo { path: path.as_ptr(), data: rom.as_ptr().cast(), size: rom.len(), meta: std::ptr::null() };
        if let Some(host) = host().as_mut().filter(|_| console.screen.is_some()) {
            host.game = Some(GameInfoExt {
                path: path.as_ptr(), archive: [std::ptr::null(); 2], folder: parent.as_ptr(), name: name.as_ptr(), end: end.as_ptr(), meta: std::ptr::null(),
                data: rom.as_ptr().cast(), size: rom.len(), in_archive: false, stays: true,
            });
        }
        let loaded = call!(library, b"retro_load_game", fn(*const GameInfo) -> bool, &game);
        if let Some(host) = host().as_mut() {
            host.game = None;
        }
        if !loaded {
            return Err("the core refuses this game".into());
        }
        let mut info = AvInfo::default();
        call!(library, b"retro_get_system_av_info", fn(*mut AvInfo), &mut info);
        if let Some(host) = host().as_mut() {
            host.rates = Some((info.fps, info.rate));
        }
        Ok(Core { library, _rom: rom, version })
    }

    /// One picture further
    pub fn run(&self, buttons: u16, pen: Option<(u8, u8)>) {
        if let Some(host) = host().as_mut() {
            (host.buttons, host.pen) = (host.console.pressed(buttons), pen);
        }
        call!(self.library, b"retro_run", fn(),);
    }

    /// Pictures and samples per second, if they have changed. European games are slower.
    pub fn rates(&self) -> Option<(f64, f64)> {
        host().as_mut()?.rates.take().filter(|(fps, rate)| *fps >= 1.0 && *rate >= 1.0)
    }

    /// The picture with its size, if there is a new one
    pub fn picture(&self) -> Option<Vec<u8>> {
        let mut guard = host();
        let host = guard.as_mut()?;
        std::mem::take(&mut host.new).then(|| host.picture.clone())
    }

    /// Left and right in turn
    pub fn sound(&self) -> Vec<i16> {
        host().as_mut().map(|host| std::mem::take(&mut host.sound)).unwrap_or_default()
    }

    pub fn reset(&self) {
        call!(self.library, b"retro_reset", fn(),);
    }

    pub fn state(&self) -> Option<Vec<u8>> {
        let size = call!(self.library, b"retro_serialize_size", fn() -> usize,);
        let mut data = vec![0; size];
        let done = size > 0 && call!(self.library, b"retro_serialize", fn(*mut c_void, usize) -> bool, data.as_mut_ptr().cast(), size);
        done.then_some(data)
    }

    pub fn restore(&self, data: &[u8]) -> bool {
        let size = call!(self.library, b"retro_serialize_size", fn() -> usize,);
        data.len() == size && call!(self.library, b"retro_unserialize", fn(*const c_void, usize) -> bool, data.as_ptr().cast(), size)
    }

    /// The memory of the card where the game saves. Empty if it has none. Some cores only know its size after the game has used it.
    pub fn card(&self) -> &mut [u8] {
        self.memory(0, 0)
    }

    /// The same before the game starts, to put the saved game there
    pub fn new_card(&self, size: usize) -> &mut [u8] {
        self.memory(0, size)
    }

    /// The clock that some cards have
    pub fn clock(&self) -> &mut [u8] {
        self.memory(1, 0)
    }

    #[allow(clippy::mut_from_ref)] // the memory belongs to the core
    fn memory(&self, id: c_uint, least: usize) -> &mut [u8] {
        let size = call!(self.library, b"retro_get_memory_size", fn(c_uint) -> usize, id).max(least);
        if size == 0 {
            return &mut [];
        }
        let data = call!(self.library, b"retro_get_memory_data", fn(c_uint) -> *mut u8, id);
        if data.is_null() { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(data, size) } }
    }
}
