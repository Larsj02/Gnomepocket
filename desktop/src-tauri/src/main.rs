//! The window of the app. What it does is in `core`, here are only the window, the icon next to the clock and the commands.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use pocket_core::app::{App, Paths};
use pocket_core::updates::Updates;
use pocket_core::{folder, FILE_NAME, NAME};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

const TRAY: &str = "--tray"; // starts without the window, only next to the clock

type Core<'a> = State<'a, Arc<App>>;

/// Settings and saved games
fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(FILE_NAME)
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn saving(result: std::io::Result<()>) -> Result<(), String> {
    result.map_err(|problem| format!("Saving didn't work: {problem}"))
}

fn pick(app: &AppHandle, title: &str) -> Option<PathBuf> {
    let mut dialog = app.dialog().file().set_title(title);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.blocking_pick_folder().and_then(|folder| folder.into_path().ok())
}

#[tauri::command]
fn view(app: AppHandle, core: Core) -> Value {
    let mut view = core.view();
    view["version"] = json!(app.package_info().version.to_string());
    view["autostart"] = json!(app.autolaunch().is_enabled().unwrap_or(false));
    view
}

/// How many games there are. Takes a moment with many files.
#[tauri::command(async)]
fn count(core: Core) -> usize {
    core.count()
}

#[tauri::command(async)]
fn add_folder(app: AppHandle, core: Core) -> Result<(), String> {
    pick(&app, "Where are your games?").map_or(Ok(()), |folder| saving(core.add_places(vec![folder])))
}

#[tauri::command]
fn remove_place(core: Core, place: PathBuf) -> Result<(), String> {
    saving(core.remove_place(&place))
}

#[tauri::command(async)]
fn choose_wow(app: AppHandle, core: Core) -> Result<(), String> {
    if let Some(folder) = pick(&app, "Where is World of Warcraft?") {
        core.choose_wow(&folder)?;
        core.connect();
    }
    Ok(())
}

/// The device in one version of WoW, on or off
#[tauri::command(async)]
fn version(core: Core, folder: PathBuf, on: bool) -> Result<(), String> {
    core.set_version(&folder, on)
}

#[tauri::command(async)]
fn connect(core: Core) {
    core.connect();
}

#[tauri::command]
fn volume(core: Core, percent: u32) {
    core.set_volume(percent);
}

#[tauri::command]
fn tray(core: Core, on: bool) -> Result<(), String> {
    saving(core.set_tray(on))
}

#[tauri::command]
fn updates(core: Core, on: bool) -> Result<(), String> {
    saving(core.set_updates(on))
}

/// If it works, the installer ends the app and starts the new one.
#[tauri::command(async)]
fn update(core: Core, updates: State<'_, Arc<Updates>>) -> Result<(), String> {
    core.update(&updates, false)
}

#[tauri::command]
fn accept(core: Core) -> Result<(), String> {
    saving(core.accept())
}

#[tauri::command]
fn autostart(app: AppHandle, on: bool) -> Result<(), String> {
    let start = app.autolaunch();
    if on { start.enable() } else { start.disable() }.map_err(|problem| format!("Autostart can't be changed: {problem}"))
}

/// Shows the folder with the saved games.
#[tauri::command]
fn open_saves() -> Result<(), String> {
    let folder = home().join("saves");
    std::fs::create_dir_all(&folder).and_then(|_| std::process::Command::new("explorer").arg(folder).spawn()).map(|_| ()).map_err(|problem| problem.to_string())
}

#[tauri::command]
fn minimize(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
fn close(window: WebviewWindow) {
    let _ = window.close(); // goes on in `on_window_event`, as with Alt+F4
}

fn main() {
    let quiet = std::env::args().any(|word| word == TRAY);
    let app = tauri::Builder::default()
        // Must be the first: a second start only brings the window to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_autostart::Builder::new().args([TRAY]).build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            view, count, add_folder, remove_place, choose_wow, version, connect, volume, tray, updates, update, accept, autostart, open_saves, minimize, close
        ])
        .setup(move |app| {
            let files = std::env::current_exe()?.parent().expect("a folder").to_path_buf();
            let handle = app.handle().clone();
            let paths = Paths {
                home: home(), emulator: files.join("pocket-emulator.exe"), core: files.join("melondsds_libretro.dll"), games: files.join("games"),
                install: true, find: folder::find,
            };
            let core = App::new(paths, move || {
                let _ = handle.emit("changed", ());
            });
            app.manage(core.clone());
            let runner = core.clone();
            std::thread::spawn(move || runner.run());
            let updates = Arc::new(Updates::new(&app.package_info().version.to_string(), &home().join("update")));
            app.manage(updates.clone());
            let (keeper, handle) = (core.clone(), app.handle().clone());
            std::thread::spawn(move || {
                let hidden = || !handle.get_webview_window("main").is_some_and(|window| window.is_visible().unwrap_or(false));
                keeper.keep_updated(&updates, hidden);
            });
            std::thread::spawn(move || core.connect());

            let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().expect("icon").clone())
                .tooltip(NAME)
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show(tray.app_handle());
                    }
                })
                .build(app)?;
            if !quiet {
                show(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                if window.state::<Arc<App>>().view()["tray"] == true {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                let good = paths.iter().filter(|path| path.is_dir() || path.extension().is_some_and(|end| end.eq_ignore_ascii_case("nds")));
                let _ = window.state::<Arc<App>>().add_places(good.cloned().collect());
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("the app could not start");
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<Arc<App>>().disconnect(); // the running game saves
        }
    });
}
