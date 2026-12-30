//! The emulator core melonDS DS, loaded as a libretro core. Everything here must happen in one thread.

use crate::wire::{HEIGHT, WIDTH};
use std::ffi::{c_char, c_uint, c_void, CStr, CString};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

const OPTIONS: [(&str, &str); 15] = [
    ("melonds_console_mode", "ds"), ("melonds_sysfile_mode", "builtin"), ("melonds_boot_mode", "direct"),
    ("melonds_render_mode", "software"), ("melonds_threaded_renderer", "enabled"), ("melonds_jit_enable", "enabled"),
    ("melonds_number_of_screen_layouts", "1"), ("melonds_screen_layout1", "top-bottom"), ("melonds_screen_gap", "0"),
    ("melonds_show_cursor", "disabled"), ("melonds_touch_mode", "auto"), ("melonds_homebrew_sdcard", "enabled"),
    ("melonds_homebrew_sync_sdcard_to_host", "enabled"), ("melonds_homebrew_readonly", "disabled"),
    ("melonds_firmware_language", LANGUAGE),
];

const LANGUAGE: &str = "?"; // the one of Windows

/// Games ask the DS for its language.
pub fn language() -> &'static str {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
        0x07 => "de",
        0x0A => "es",
        0x0C => "fr",
        0x10 => "it",
        0x11 => "ja",
        _ => "en",
    }
}

/// What the callbacks of the core read and write
struct Host {
    options: Vec<(CString, CString)>,
    folder: CString,
    picture: Vec<u8>,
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
    let guard = host();
    let Some(host) = guard.as_ref() else { return false };
    match command & 0xFFFF {
        3 => *data.cast::<bool>() = true, // can repeat a picture
        9 | 30 | 31 => *data.cast::<*const c_char>() = host.folder.as_ptr(), // folders for system, assets and saves
        10 => return *data.cast::<i32>() == 1, // XRGB8888
        15 => {
            let variable = &mut *data.cast::<Variable>();
            let key = CStr::from_ptr(variable.key);
            let Some((_, value)) = host.options.iter().find(|(known, _)| known.as_c_str() == key) else { return false };
            variable.value = value.as_ptr();
        }
        17 => *data.cast::<bool>() = false, // options never change
        52 => *data.cast::<c_uint>() = 2,
        11 | 13 | 16 | 18 | 35 | 37 | 53 | 54 | 55 | 67 | 68 | 69 | 70 => {}
        _ => return false,
    }
    true
}

unsafe extern "C" fn video(data: *const c_void, width: c_uint, height: c_uint, pitch: usize) {
    if data.is_null() || width as usize != WIDTH || height as usize != HEIGHT {
        return;
    }
    if let Some(host) = host().as_mut() {
        host.picture.clear();
        for y in 0..HEIGHT {
            host.picture.extend_from_slice(std::slice::from_raw_parts(data.cast::<u8>().add(y * pitch), WIDTH * 4));
        }
        host.new = true;
    }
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
    match (device & 0xFF, id, host.pen) {
        (JOYPAD, 256, _) => host.buttons as i16,
        (JOYPAD, id, _) if id < 16 => (host.buttons >> id & 1) as i16,
        // The pointer goes from -32767 to 32767 over the whole picture, the pen only over the lower half.
        (POINTER, 0, Some((x, _))) => ((x as f32 + 0.5) / WIDTH as f32 * 65534.0 - 32767.0) as i16,
        (POINTER, 1, Some((_, y))) => ((y as f32 + 192.5) / HEIGHT as f32 * 65534.0 - 32767.0) as i16,
        (POINTER, 2 | 3, Some(_)) => 1, // pressed, and one finger
        _ => 0,
    }
}

pub struct Core {
    library: libloading::Library,
    _rom: Vec<u8>, // the core reads from it
    pub version: String,
    pub fps: f64,
    pub rate: f64,
}

macro_rules! call {
    ($self:expr, $name:literal, fn($($kind:ty),*) $(-> $out:ty)?, $($value:expr),*) => {
        unsafe { $self.get::<unsafe extern "C" fn($($kind),*) $(-> $out)?>($name).expect("a libretro core")($($value),*) }
    };
}

impl Core {
    /// `folder` is where the core may put its own files.
    pub fn load(file: &Path, path: &Path, rom: Vec<u8>, folder: &Path) -> Result<Core, String> {
        let text = |text: &str| CString::new(text).map_err(|_| "a strange path".to_string());
        *host() = Some(Host {
            options: OPTIONS.iter().map(|(key, value)| (CString::new(*key).unwrap(), CString::new(if *value == LANGUAGE { language() } else { *value }).unwrap())).collect(),
            folder: text(&folder.to_string_lossy())?,
            picture: Vec::with_capacity(WIDTH * HEIGHT * 4), new: false, sound: Vec::new(), buttons: 0, pen: None,
        });
        let library = unsafe { libloading::Library::new(file) }.map_err(|problem| format!("core: {problem}"))?;
        call!(library, b"retro_set_environment", fn(unsafe extern "C" fn(c_uint, *mut c_void) -> bool), environment);
        call!(library, b"retro_set_video_refresh", fn(unsafe extern "C" fn(*const c_void, c_uint, c_uint, usize)), video);
        call!(library, b"retro_set_audio_sample", fn(unsafe extern "C" fn(i16, i16)), sample);
        call!(library, b"retro_set_audio_sample_batch", fn(unsafe extern "C" fn(*const i16, usize) -> usize), samples);
        call!(library, b"retro_set_input_poll", fn(unsafe extern "C" fn()), poll);
        call!(library, b"retro_set_input_state", fn(unsafe extern "C" fn(c_uint, c_uint, c_uint, c_uint) -> i16), input);
        call!(library, b"retro_init", fn(),);
        let mut system: SystemInfo = unsafe { std::mem::zeroed() };
        call!(library, b"retro_get_system_info", fn(*mut SystemInfo), &mut system);
        let version = unsafe { CStr::from_ptr(system.version) }.to_string_lossy().into_owned();
        let path = text(&path.to_string_lossy())?;
        let game = GameInfo { path: path.as_ptr(), data: rom.as_ptr().cast(), size: rom.len(), meta: std::ptr::null() };
        if !call!(library, b"retro_load_game", fn(*const GameInfo) -> bool, &game) {
            return Err("the core refuses this game".into());
        }
        let mut info = AvInfo::default();
        call!(library, b"retro_get_system_av_info", fn(*mut AvInfo), &mut info);
        Ok(Core { library, _rom: rom, version, fps: info.fps, rate: info.rate })
    }

    /// One picture further
    pub fn run(&self, buttons: u16, pen: Option<(u8, u8)>) {
        if let Some(host) = host().as_mut() {
            (host.buttons, host.pen) = (buttons, pen);
        }
        call!(self.library, b"retro_run", fn(),);
    }

    /// The picture, if there is a new one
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

    /// The memory of the card where the game saves. Empty if it has none.
    pub fn card(&self) -> &mut [u8] {
        const SAVE: c_uint = 0;
        let size = call!(self.library, b"retro_get_memory_size", fn(c_uint) -> usize, SAVE);
        let data = call!(self.library, b"retro_get_memory_data", fn(c_uint) -> *mut u8, SAVE);
        if data.is_null() || size == 0 { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(data, size) } }
    }
}
