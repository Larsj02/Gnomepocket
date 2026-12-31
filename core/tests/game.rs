//! The whole way on one PC: the real addon in a fake WoW, the real app, the real emulator and free games.

#[path = "../../../GnomeLink/rust/tests/common/mod.rs"]
mod common;
#[path = "../../emulator/tests/common/small.rs"]
mod small;
use common::Wow;
use gnomelink::eye::{Eye, Game};
use pocket_core::app::{App, Paths};
use pocket_core::{ADDON, HINGE};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const TRAFFIC: &str = "Traffic_Escape_DS.nds";
const DELVE: &str = "delve-v2.5.1.nds";

/// Looks at the fake game instead of the screen.
struct Fake(Arc<Mutex<Wow>>, PathBuf);

impl Eye for Fake {
    fn games(&mut self) -> Vec<Game> {
        vec![Game { window: 1, minimized: false, width: 1920, program: Some(self.1.join("Wow.exe")), start: Some(SystemTime::now()) }]
    }
    fn grab(&mut self, _: &Game, x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
        Some(self.0.lock().unwrap().grab(x, y, w, h, None))
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

struct World {
    wow: Arc<Mutex<Wow>>,
    app: Option<Arc<App>>,
    home: tempfile::TempDir,
    other: Option<Arc<Mutex<Wow>>>, // a second version of the game
}

/// The program must be built before: cargo build -p pocket-emulator
fn emulator() -> PathBuf {
    let folder = std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().to_path_buf();
    folder.join("pocket-emulator.exe")
}

impl World {
    /// None if the free games or the core are missing.
    fn new(games: &[&str]) -> Option<World> {
        World::with(games, &["_forever_"])
    }

    fn with(games: &[&str], versions: &[&str]) -> Option<World> {
        let missing = |file: &Path| !file.exists();
        if games.iter().any(|game| missing(&root().join("roms").join(game))) || missing(&root().join("vendor/melondsds_libretro.dll")) || missing(&emulator()) {
            println!("SKIPPED: a game, the core or the emulator is missing");
            return None;
        }
        let home = tempfile::tempdir().unwrap();
        let mut wows: Vec<_> = versions.iter().map(|version| {
            let game = home.path().join(version);
            let data = game.join("Interface").join("AddOns").join(format!("{ADDON}_Data"));
            common::fonts(&data);
            std::fs::write(data.join("d9207.ttf"), "").unwrap();
            std::fs::write(game.join("Wow.exe"), "").unwrap();
            gnomelink::ring::Ring::setup(&data, 256, 384 + HINGE).unwrap();
            let wow = Wow::new(&data);
            wow.lua.load(include_str!("game.lua")).set_name("game.lua").exec().unwrap();
            wow.lua.load(include_str!("look.lua")).set_name("look.lua").exec().unwrap();
            (game, Arc::new(Mutex::new(wow)))
        }).collect();
        let app = App::new(Paths { home: home.path().join("home"), emulator: emulator(), cores: root().join("vendor"), games: home.path().join("free"), install: true, find: Vec::new }, || {});
        app.add_places(games.iter().map(|game| root().join("roms").join(game)).collect()).unwrap();
        app.choose_wow(&wows[0].0).unwrap();
        app.connect_with(|folder| {
            let (game, wow) = wows.iter().find(|(game, _)| game == folder).unwrap();
            Fake(wow.clone(), game.clone())
        });
        assert_eq!(app.view()["problem"], serde_json::Value::Null);
        let loop_app = app.clone();
        std::thread::spawn(move || loop_app.run());
        // The addon as the app has just installed it
        for (game, wow) in &wows {
            let wow = wow.lock().unwrap();
            let ns = wow.addon(ADDON);
            for file in ["Core.lua", "Consoles.lua", "Input.lua", "Device.lua", "Fold.lua", "Panels.lua", "Window.lua", "Minimap.lua"] {
                let code = std::fs::read(game.join("Interface").join("AddOns").join(ADDON).join(file)).unwrap();
                wow.lua.load(code).set_name(format!("@{file}")).call::<()>((ADDON, &ns)).unwrap();
            }
            // Only the test of the introduction wants to see it.
            wow.lua.load(format!("GnomepocketDB = {{ seen = true }} fire('ADDON_LOADED', '{ADDON}')")).exec().unwrap();
        }
        let wow = wows.remove(0).1;
        Some(World { wow, app: Some(app), home, other: wows.pop().map(|(_, wow)| wow) })
    }

    fn app(&self) -> &Arc<App> {
        self.app.as_ref().unwrap()
    }

    fn run(&self, code: &str) {
        self.wow.lock().unwrap().lua.load(code).exec().unwrap();
    }

    fn get<T: mlua::FromLua>(&self, code: &str) -> T {
        self.wow.lock().unwrap().get(code)
    }

    /// Plays until something is true.
    fn until(&self, seconds: f32, mut good: impl FnMut() -> bool) -> bool {
        let (start, mut last) = (Instant::now(), Instant::now());
        while start.elapsed().as_secs_f32() < seconds {
            self.wow.lock().unwrap().step(last.elapsed().as_secs_f64());
            last = Instant::now();
            if good() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(7));
        }
        false
    }

    fn play(&self, seconds: f32) {
        self.until(seconds, || false);
    }

    fn sees(&self, text: &str, seconds: f32) {
        assert!(self.until(seconds, || self.get(&format!("see('{text}')"))), "{text} is missing");
    }

    fn picture(&self) -> Vec<u8> {
        let mut both = self.wow.lock().unwrap().grab(0, 100, 256, 384 + HINGE as i32, Some((0, 100)));
        let hinge = both.drain(256 * 192 * 4..256 * (192 + HINGE) * 4).filter(|byte| *byte > 0).count();
        assert!(hinge == 0 || both.iter().all(|byte| *byte == both[0]), "the hinge must stay dark");
        both
    }

    /// For tools/look.py
    fn look(&self, folder: &Path, name: &str) {
        std::fs::write(folder.join(name).with_extension("json"), self.get::<mlua::String>("dump()").as_bytes()).unwrap();
        std::fs::write(folder.join(name).with_extension("raw"), self.wow.lock().unwrap().grab(0, 100, 256, 448, Some((0, 100)))).unwrap();
    }

    /// How many different pictures arrive?
    fn moving(&self, seconds: f32) -> usize {
        let (mut last, mut count) = (self.picture(), 0);
        self.until(seconds, || {
            let new = self.picture();
            count += (new != last) as usize;
            last = new;
            false
        });
        count
    }
}

fn different(one: &[u8], two: &[u8]) -> usize {
    one.chunks(4).zip(two.chunks(4)).filter(|(a, b)| a != b).count()
}

#[test]
fn playing_with_the_pen() {
    let Some(world) = World::new(&[TRAFFIC, DELVE]) else { return };
    world.run("SlashCmdList.GNOMEPOCKET('')");
    world.sees("Connecting", 1.0);
    assert!(world.until(5.0, || world.get::<String>("titles()") != ""), "no list");
    let titles: String = world.get("titles()");
    assert_eq!(titles.split(';').count(), 2, "{titles}");
    assert!(world.get::<String>("icon('raffic')").ends_with("i01.tga"));
    world.run("choose('raffic')");
    world.sees("Starting", 1.0);
    world.sees("The game has your keyboard", 10.0);
    world.play(4.0);
    let menu = world.picture();
    assert!(menu.iter().filter(|byte| **byte > 60).count() > 10000, "the picture is dark");
    world.run("touch(true, 22, 40)");
    world.play(0.1);
    world.run("touch(false, 22, 40)");
    assert!(world.until(5.0, || different(&menu, &world.picture()) > 20000), "the pen does nothing");
    // Volume comes from the game and is remembered.
    world.run("click('Menu') wheel(-3) slide(35)");
    assert!(world.until(1.0, || world.app().view()["volume"] == 35));
    // The color of the case too, for the window of the app
    assert_eq!(world.app().view()["color"], 1);
    world.run("for _, f in ipairs(everything()) do if f.colors and f:IsVisible() and f.colors[4].shown then f.colors[4].scripts.OnClick(f.colors[4]) end end");
    assert!(world.until(1.0, || world.app().view()["color"] == 4));
    // The app ends, for example because the PC restarts it.
    assert!(world.app().view()["playing"].is_string());
}

#[test]
fn keys_fight_closing_and_states() {
    let Some(world) = World::new(&[DELVE]) else { return };
    world.run("SlashCmdList.GNOMEPOCKET('')");
    assert!(world.until(5.0, || world.get::<String>("titles()") != ""), "no list");
    world.run("choose('')");
    world.sees("The game has your keyboard", 10.0);
    world.play(3.0);
    let before = world.picture();
    for key in ["ENTER", "L", "K"] {
        world.run(&format!("key('{key}', true)"));
        world.play(0.1);
        world.run(&format!("key('{key}', false)"));
        world.play(0.8);
    }
    assert!(different(&before, &world.picture()) > 500, "the keys do nothing");
    // Saving and loading over the menu
    world.run("click('Menu')");
    world.play(0.6);
    assert!(world.moving(0.6) <= 1, "it goes on behind the menu");
    world.run("click('Save state')");
    world.sees("State saved.", 5.0);
    assert!(!world.get::<bool>("see('Load state')"), "the menu stays open");
    world.run("click('Menu') click('Load state')");
    world.sees("State loaded.", 5.0);
    // A fight puts the device away at once. When it is taken out again, the same game goes on.
    world.run("fighting = true fire('PLAYER_REGEN_DISABLED')");
    assert!(!world.get::<bool>("keyboard()") && !world.get::<bool>("GnomepocketWindow:IsShown()"));
    world.play(1.5);
    assert!(world.moving(1.0) <= 1, "it goes on during the fight");
    world.run("fighting = false fire('PLAYER_REGEN_ENABLED')");
    assert!(!world.get::<bool>("GnomepocketWindow:IsShown()"), "it stays away until the player wants it");
    world.run("SlashCmdList.GNOMEPOCKET('')");
    assert!(world.until(5.0, || !world.get::<bool>("see('Connecting')")));
    assert!(world.get::<String>("titles()").is_empty());
    assert!(world.app().view()["playing"].is_string());
    // A crash of the emulator is said in the game, and the list is the way out.
    world.app().crash();
    assert!(world.until(3.0, || world.app().view()["why"] == "crashed"));
    world.wow.lock().unwrap().step(25.0); // time for the next question whether everything is well
    world.sees("The game has crashed", 5.0);
    world.run("click('Try again')");
    assert!(world.until(5.0, || world.get::<String>("titles()") != ""), "no list after the crash");
    world.run("choose('')");
    world.sees("The game has your keyboard", 10.0);
    assert!(world.home.path().join("home/settings.json").exists());
}

/// From the DS to every other console and back, on the devices with one screen
type Size = (usize, usize);

#[test]
fn handhelds() {
    consoles(&[("gb", "libbet.gb", "upright", (160, 144)), ("gbc", "ucity.gbc", "upright", (160, 144)), ("gba", "240p.gba", "wide", (240, 160)), ("gg", "waternet.gg", "wide", (160, 144))]);
}

#[test]
fn consoles_for_the_television() {
    consoles(&[("sms", "gridrider.sms", "wide", (256, 192)), ("nes", "thwaite.nes", "wide", (256, 240)), ("md", "breakout.md", "wide", (320, 240)), ("pce", "small.pce", "wide", (352, 240))]);
}

fn consoles(games: &[(&str, &str, &str, Size)]) {
    let files: Vec<_> = games.iter().map(|game| game.1).filter(|file| *file != "small.pce").chain([DELVE]).collect();
    let Some(world) = World::new(&files) else { return };
    let free = world.home.path().join("free");
    std::fs::create_dir_all(&free).unwrap();
    if games.iter().any(|game| game.0 == "pce") {
        std::fs::write(free.join("small.pce"), small::small("pce")).unwrap();
    }
    let list = |world: &World| assert!(world.until(5.0, || !world.get::<String>("titles()").is_empty()), "no list");
    let size = "GnomepocketWindow.w .. ' ' .. GnomepocketWindow.h";
    let fold: String = {
        world.run("SlashCmdList.GNOMEPOCKET('')");
        list(&world);
        world.run("choose('Delve')");
        world.sees("The game has your keyboard", 10.0);
        world.play(1.0);
        assert!(world.moving(1.0) > 5);
        world.get(size)
    };
    let mut seen = Vec::new();
    for (i, (id, file, form, (wide, high))) in games.iter().copied().enumerate() {
        // In turn over the menu at the minimap and over the chat
        if i % 2 == 0 {
            world.run("GnomepocketMinimapButton.scripts.OnClick(GnomepocketMinimapButton, 'RightButton')");
            assert_eq!(world.get::<usize>("#menu"), 9, "{id}");
            world.run(&format!("pick(({{ gb = 'Game Boy', gba = 'Game Boy Advance', sms = 'Master System', md = 'Mega Drive' }}).{id})"));
        } else {
            world.run(&format!("SlashCmdList.GNOMEPOCKET('{id}')"));
        }
        let title = file.split('.').next().unwrap();
        assert!(world.until(5.0, || world.get::<String>("titles()") == format!("All games;{title}")), "{id}: {}", world.get::<String>("titles()"));
        let device: String = world.get(size);
        assert_ne!(device, fold, "{id}");
        assert_eq!(device == "324 500", form == "upright", "{id}: {device}");
        assert!(world.app().view()["playing"].is_string(), "the game before waits");
        world.run(&format!("choose('{title}')"));
        world.sees("The game has your keyboard", 10.0);
        assert_eq!(world.get::<String>(size), device, "{id}");
        world.play(2.0);
        // The picture lies on its side in the files, and only the part with it is shown.
        let raw = || world.wow.lock().unwrap().grab(0, 100, 256, 448, Some((0, 100)));
        let mut before = Vec::new();
        assert!(world.until(3.0, || { // some games are black for a moment
            before = raw();
            before.iter().any(|byte| *byte > 60)
        }), "{id}: dark");
        let outside = before.chunks(4).enumerate().filter(|(at, dot)| (at / 256 >= wide || at % 256 >= high) && dot[..3] != [0; 3]).count();
        assert_eq!(outside, 0, "{id}: something beside the picture");
        let corners: Vec<f32> = world.get("shown_corners()");
        assert_eq!(corners, [0.0, 0.0, high as f32 / 256.0, 0.0, 0.0, wide as f32 / 512.0, high as f32 / 256.0, wide as f32 / 512.0], "{id}");
        let mut most = 0;
        for key in ["K", "ENTER", "S", "L"] {
            world.run(&format!("key('{key}', true)"));
            world.play(0.3);
            most = most.max(different(&before, &raw()));
            world.run(&format!("key('{key}', false)"));
            world.play(0.7);
            most = most.max(different(&before, &raw()));
        }
        assert!(most > 100, "{id}: the keys do nothing, {most}");
        assert!(!seen.contains(&before), "{id}: still the picture of the last one");
        seen.push(before);
        world.run("click('Menu') click('Save state')");
        world.sees("State saved.", 5.0);
        world.run("click('Menu') click('Load state')");
        world.sees("State loaded.", 5.0);
        // The keys page only has the buttons of this console.
        world.run("click('Menu') choose('Keys') wheel(-20)");
        assert_eq!(world.get::<String>("titles()").contains("Select"), ["gb", "gbc", "gba", "nes", "pce"].contains(&id), "{id}");
        world.run("click('Menu') click('Menu')");
        // Away and out again: the same device, and the game goes on.
        if i == 0 || i == 2 {
            world.run("SlashCmdList.GNOMEPOCKET('')");
            world.play(1.0);
            world.run("SlashCmdList.GNOMEPOCKET('')");
            world.play(1.5);
            assert_eq!((world.get::<String>(size), world.get::<String>("titles()")), (device, String::new()), "{id}");
        }
    }
    // Back to the DS over the list of all games
    world.run("click('Games')");
    world.play(1.0);
    assert!(world.until(5.0, || world.get::<String>("titles()").split(';').count() == 4), "{}", world.get::<String>("titles()"));
    world.run("wheel(-20)");
    let last: String = world.get("titles()");
    world.run(if last.contains("Delve") { "choose('Delve')" } else { "wheel(20) choose('Delve')" });
    world.sees("The game has your keyboard", 10.0);
    assert_eq!(world.get::<String>(size), fold);
    world.play(1.0);
    assert!(world.moving(1.0) > 5);
    // The introduction needs both screens, also on another device.
    world.run("SlashCmdList.GNOMEPOCKET('gb')");
    list(&world);
    world.run("click('Menu') wheel(-20) choose('Introduction')");
    world.sees("Welcome", 0.1);
    assert_eq!(world.get::<String>(size), fold);
}

/// Every console that has no game yet says which files it needs.
#[test]
fn consoles_without_games() {
    let Some(world) = World::new(&[DELVE]) else { return };
    for (id, words) in [("gba", ".gba"), ("md", ".md, .gen"), ("gb", ".gb")] {
        world.run(&format!("SlashCmdList.GNOMEPOCKET('{id}')"));
        world.sees(&format!("Put {words} files into your folder."), 5.0);
        assert_eq!(world.get::<String>("titles()"), "All games;No games yet");
    }
    world.run("choose('No games yet')"); // nothing happens
    world.run("click('Menu') choose('Keys')");
    assert!(!world.get::<bool>("see('No games yet')") && world.get::<bool>("see('None')"), "no key yet to open and close");
    world.run("click('Menu') click('Menu')");
    assert!(world.until(5.0, || world.get::<String>("titles()") == "All games;No games yet"), "{}", world.get::<String>("titles()"));
    world.run("choose('All games')");
    assert!(world.until(5.0, || world.get::<String>("titles()").contains("Delve")), "{}", world.get::<String>("titles()"));
    world.run("SlashCmdList.GNOMEPOCKET('ds')");
    assert!(world.until(5.0, || world.get::<String>("titles()") == "All games;Delve v2.5.1"), "{}", world.get::<String>("titles()"));
}

/// Writes down what everything looks like, see tools/look.py.
#[test]
#[ignore]
fn look() {
    let folder = PathBuf::from(std::env::var("GNOMEPOCKET_LOOK").expect("GNOMEPOCKET_LOOK, a folder"));
    let all = [DELVE, "libbet.gb", "240p.gba", "gridrider.sms", "thwaite.nes", "breakout.md"];
    let Some(world) = World::new(&all) else { return };
    let shot = |name: &str| {
        world.play(1.2);
        world.look(&folder, name);
    };
    world.run("SlashCmdList.GNOMEPOCKET('')");
    shot("ds-list");
    for (id, title) in [("ds", "Delve"), ("gb", "libbet"), ("gba", "240p"), ("sms", "gridrider"), ("nes", "thwaite"), ("md", "breakout")] {
        world.run(&format!("SlashCmdList.GNOMEPOCKET('{id}')"));
        shot(&format!("{id}-games"));
        world.run(&format!("choose('{title}')"));
        world.sees("The game has your keyboard", 10.0);
        world.play(3.0);
        shot(&format!("{id}-plays"));
        world.run("click('Menu')");
        shot(&format!("{id}-menu"));
        world.run("wheel(-20)");
        shot(&format!("{id}-menu-end"));
        world.run("wheel(20) choose('Keys')");
        shot(&format!("{id}-keys"));
        world.run("click('Menu') click('Menu')");
    }
    world.run("SlashCmdList.GNOMEPOCKET('gg')");
    shot("gg-empty");
}

#[test]
fn introduction_own_key_and_size() {
    let Some(world) = World::new(&[DELVE]) else { return };
    world.run("GnomepocketDB.seen = nil SlashCmdList.GNOMEPOCKET('')");
    assert_eq!(world.get::<f32>("GnomepocketWindow.alpha"), 0.0, "it opens first");
    world.play(0.8);
    assert_eq!(world.get::<f32>("GnomepocketWindow.alpha"), 1.0);
    world.sees("Welcome", 0.1);
    world.run("choose('Next')");
    world.sees("W A S D are the direction buttons, L and K are A and B", 0.1);
    world.run("choose('Keys') choose('Back')");
    world.sees("How to play", 0.1);
    // A key of the player: a button of the console can't have it, and it says what the key did before.
    world.run("choose('Next') choose('Open and close') key('K', true)");
    world.sees("Taken: B", 0.1);
    world.run("hold('SHIFT', true) key('LSHIFT', true) key('B', true) hold('SHIFT', false)");
    world.sees("SHIFT-B", 0.1);
    world.sees("Instead of: Open all bags", 0.1);
    assert!(!world.get::<bool>("keyboard()"));
    world.run("choose('Next')");
    world.sees("Flight Mode", 0.1);
    world.run("choose(\"Let's go\")");
    assert!(world.until(5.0, || world.get::<String>("titles()").starts_with("Delve")), "no list");
    assert!(world.get::<bool>("GnomepocketDB.seen"));
    world.run("choose('')");
    world.sees("The game has your keyboard", 10.0);
    // It closes while the game has the keyboard, and opens again from anywhere. Then the game goes on.
    let window = "GnomepocketWindow:IsShown()";
    world.run("hold('SHIFT', true) key('B', true)");
    assert!(!world.get::<bool>(window) && !world.get::<bool>("keyboard()"));
    world.play(1.0);
    assert!(world.get::<bool>("press('SHIFT-B')") && world.get::<bool>(window));
    assert!(world.until(5.0, || world.get::<bool>("keyboard()")), "the game does not go on");
    assert!(world.moving(1.0) > 5);
    // Back and forth in the middle of the movement
    world.run("hold('SHIFT', false) press('SHIFT-B') step(0.1) press('SHIFT-B')");
    world.play(1.0);
    assert!(world.get::<bool>(window) && world.get::<f32>("GnomepocketWindow.alpha") == 1.0);
    // In combat the key can't be changed. It is caught up on afterwards.
    world.run("fighting = true click('Menu') choose('Keys') wheel(-20) choose('Defaults') fighting = false");
    assert!(world.get::<bool>("press('SHIFT-B')"), "still the old one");
    world.run("fire('PLAYER_REGEN_ENABLED')");
    assert!(!world.get::<bool>("press('SHIFT-B')"));
    // The corner changes the size, whole steps catch it.
    world.play(1.0);
    world.run("if not GnomepocketWindow:IsShown() then SlashCmdList.GNOMEPOCKET('') end step(1)");
    world.run("local c = corner() c.scripts.OnMouseDown(c) mouse = { mouse[1] + 200, mouse[2] - 240 } step(0.02) c.scripts.OnMouseUp(c)");
    let dots: f32 = world.get("GnomepocketDB.dots or 0");
    assert!(dots >= 0.5, "{dots}");
    world.run("mouse = { mouse[1] + 200, mouse[2] - 240 } step(0.02)");
    assert_eq!(world.get::<f32>("GnomepocketDB.dots"), dots, "it goes on after letting go");
    world.run("SlashCmdList.GNOMEPOCKET('reset')");
    assert!(world.get::<bool>("GnomepocketDB.dots == nil"));
}

/// The same running game in two versions of WoW, one after the other
#[test]
fn from_one_version_to_the_other() {
    let Some(mut world) = World::with(&[DELVE], &["_forever_", "_retail_"]) else { return };
    let ptr = world.home.path().join("_ptr_");
    std::fs::create_dir_all(&ptr).unwrap();
    std::fs::write(ptr.join("WowT.exe"), "").unwrap();
    world.run("SlashCmdList.GNOMEPOCKET('')");
    assert!(world.until(5.0, || world.get::<String>("titles()") != ""), "no list");
    world.run("choose('')");
    world.sees("The game has your keyboard", 10.0);
    world.play(1.0);
    assert!(world.moving(1.0) > 5);
    world.run("SlashCmdList.GNOMEPOCKET('')");
    world.play(1.5);
    // Now the other one. It shows the game that runs already, and goes on when the player clicks.
    let first = std::mem::replace(&mut world.wow, world.other.take().unwrap());
    world.run("SlashCmdList.GNOMEPOCKET('')");
    assert!(world.until(5.0, || !world.get::<bool>("see('Connecting')")));
    assert!(world.get::<String>("titles()").is_empty(), "the game goes on, no list");
    world.play(1.0);
    assert!(world.moving(1.0) > 5, "no picture in the second version");
    let before = world.picture();
    world.run("touch(true, 5, 5) touch(false, 5, 5) key('L', true)");
    world.play(0.2);
    world.run("key('L', false)");
    world.play(1.0);
    assert!(different(&before, &world.picture()) > 500, "the keys of the second version do nothing");
    drop(first);
    // The app knows all versions, test realms are off.
    let eye = world.wow.clone();
    let connect = || world.app().connect_with(|folder| Fake(eye.clone(), folder.into()));
    connect();
    let versions = |world: &World| {
        let mut all: Vec<_> = world.app().view()["versions"].as_array().unwrap().iter().map(|v| (v["name"].as_str().unwrap().to_string(), v["on"] == true)).collect();
        all.sort();
        all
    };
    assert_eq!(versions(&world), [("Forever".into(), true), ("PTR".into(), false), ("Retail".into(), true)]);
    assert!(!ptr.join("Interface").exists());
    // An open WoW keeps its files.
    let problem = world.app().set_version_with(&world.home.path().join("_retail_"), false, |folder| Fake(eye.clone(), folder.into()));
    assert_eq!(problem.unwrap_err(), "Close Retail first.");
}

/// Eyes that see no game
struct Nothing;

impl Eye for Nothing {
    fn games(&mut self) -> Vec<Game> {
        Vec::new()
    }
    fn grab(&mut self, _: &Game, _: i32, _: i32, _: i32, _: i32) -> Option<Vec<u8>> {
        None
    }
}

#[test]
fn a_version_on_and_off() {
    let home = tempfile::tempdir().unwrap();
    let folder = |name: &str| home.path().join(name);
    for (version, program) in [("_classic_era_", "WowClassic.exe"), ("_ptr_", "WowT.exe")] {
        std::fs::create_dir_all(folder(version)).unwrap();
        std::fs::write(folder(version).join(program), "").unwrap();
    }
    let app = App::new(Paths { home: folder("home"), emulator: folder("x"), cores: folder("x"), games: folder("x"), install: true, find: Vec::new }, || {});
    app.connect_with(|_| Nothing);
    assert_eq!(app.view()["status"], "no_wow");
    assert!(app.choose_wow(tempfile::tempdir().unwrap().path()).is_err());
    app.choose_wow(home.path()).unwrap();
    app.connect_with(|_| Nothing);
    assert_eq!(app.view()["status"], "no_game");
    let there = |version: &str| (folder(version).join("Interface/AddOns/GnomeDS/Core.lua").exists(), folder(version).join("Interface/AddOns/GnomeDS_Data/p0001.tga").exists());
    assert_eq!((there("_classic_era_"), there("_ptr_")), ((true, true), (false, false)));
    app.set_version_with(&folder("_ptr_"), true, |_| Nothing).unwrap();
    app.set_version_with(&folder("_classic_era_"), false, |_| Nothing).unwrap();
    assert_eq!((there("_classic_era_"), there("_ptr_")), ((false, false), (true, true)));
    app.set_version_with(&folder("_ptr_"), false, |_| Nothing).unwrap();
    assert_eq!(app.view()["status"], "no_version");
    // It is remembered.
    let again = App::new(Paths { home: folder("home"), emulator: folder("x"), cores: folder("x"), games: folder("x"), install: true, find: Vec::new }, || {});
    again.connect_with(|_| Nothing);
    assert_eq!(again.view()["status"], "no_version");
}

#[test]
fn flights() {
    let Some(world) = World::new(&[DELVE]) else { return };
    let fly = |on: bool| {
        world.run(&format!("taxi = {on} fire('{}')", if on { "PLAYER_CONTROL_LOST" } else { "PLAYER_CONTROL_GAINED" }));
        world.play(1.0);
    };
    let window = "GnomepocketWindow ~= nil and GnomepocketWindow:IsShown()";
    fly(true);
    assert!(!world.get::<bool>(window), "it is off until the player wants it");
    fly(false);
    world.run("SlashCmdList.GNOMEPOCKET('')");
    assert!(world.until(5.0, || world.get::<String>("titles()") != ""), "no list");
    world.run("choose('')");
    world.sees("The game has your keyboard", 10.0);
    fly(true);
    fly(false);
    assert!(world.moving(1.0) > 5, "landing does not stop the game");
    world.run("click('Menu') wheel(-3) click('Flight Mode') GnomepocketWindow:Hide()");
    world.play(1.5);
    // Other things take the control away too.
    world.run("fire('PLAYER_CONTROL_LOST')");
    world.play(2.5);
    world.run("fire('PLAYER_CONTROL_GAINED')");
    assert!(!world.get::<bool>(window), "that was no flight");
    fly(true);
    assert!(world.get::<bool>(window), "it opens on a flight");
    world.sees("The game has your keyboard", 5.0);
    assert!(world.moving(1.0) > 5, "the game goes on");
    fly(false);
    assert!(world.moving(1.0) > 5, "the pause has its own switch");
    world.run("click('Menu') wheel(-3) click('Pause after landing') click('Menu')");
    fly(true);
    assert!(world.moving(1.0) > 5);
    fly(false);
    world.sees("You have landed", 0.1);
    assert!(!world.get::<bool>("keyboard()"));
}

#[test]
fn a_fresh_start_has_a_free_game() {
    let Some(world) = World::new(&[]) else { return };
    if !root().join("roms").join(DELVE).exists() {
        return println!("SKIPPED: the game is missing");
    }
    let free = world.home.path().join("free");
    std::fs::create_dir_all(&free).unwrap();
    std::fs::copy(root().join("roms").join(DELVE), free.join("Delve.nds")).unwrap();
    world.run("SlashCmdList.GNOMEPOCKET('')");
    assert!(world.until(5.0, || world.get::<String>("titles()").starts_with("Delve")), "{}", world.get::<String>("titles()"));
    world.sees("Your own games", 0.1);
    assert_eq!(world.app().count(), 0);
    world.run("choose('Your own')"); // only a hint
    assert!(world.get::<bool>("see('Your own games')"));
}

#[test]
fn without_the_app() {
    let Some(mut world) = World::new(&[]) else { return };
    let app = world.app.take().unwrap();
    app.disconnect();
    world.run("SlashCmdList.GNOMEPOCKET('')");
    world.sees("Start Gnome Pocket on your PC", 14.0);
}

/// The addon carries a copy of GnomeLink. It must be the one that the app is built with.
#[test]
fn the_same_gnomelink() {
    let (ours, theirs) = (root().join("addon/GnomeDS/GnomeLink"), root().join("../GnomeLink/lua/GnomeLink"));
    for file in ["Core.lua", "Line.lua", "Data.lua", "Screen.lua"] {
        assert_eq!(std::fs::read(ours.join(file)).unwrap(), std::fs::read(theirs.join(file)).unwrap(), "{file}");
    }
}
