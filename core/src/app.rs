//! The heart of the app: connects the game, the emulator and the settings.

use crate::emulator::{Emulator, News};
use crate::library::{Game, Library};
use crate::settings::Settings;
use crate::updates::Updates;
use crate::{icons, notice, picture, wow, ADDON, ID, PROTOCOL};
use gnomelink::eye::{Eye, Screen};
use gnomelink::{folder, Ask, Config, Link, Status};
use pocket_emulator::consoles::{language, Console, CONSOLES};
use serde_json::{json, Value};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const STEP: Duration = Duration::from_millis(3); // how often keys go from the game to the emulator
const GRACE: Duration = Duration::from_millis(700); // so long the line may be gone before the game pauses
const LOADING: Duration = Duration::from_secs(20);
const SAVING: Duration = Duration::from_secs(10);

/// `link:SetState(flags, buttons, x, y)` in the addon
const PLAY: u16 = 1; // the window is open and not paused
const PEN: u16 = 2;
/// Events of the addon
const VOLUME: u16 = 1; // and the percent
const RESET: u16 = 2;
const COLOR: u16 = 3; // and its number

const LOOK: Duration = Duration::from_secs(24 * 3600); // for a new version
const RETRY: Duration = Duration::from_secs(3600);
const CALM: Duration = Duration::from_secs(60); // between two checks whether nobody plays

pub struct Paths {
    /// Settings and saved games
    pub home: PathBuf,
    pub emulator: PathBuf,
    /// Folder with the cores of all consoles
    pub cores: PathBuf,
    /// Free games that come with the app
    pub games: PathBuf,
    /// Put the addon into the game?
    pub install: bool,
    /// Finds the versions of WoW on this PC, usually `folder::find`.
    pub find: fn() -> Vec<PathBuf>,
}

/// The running game
struct Play {
    game: Game,
    emulator: Emulator,
    answers: Receiver<Value>,
    running: Option<bool>, // what we have told the emulator
    input: (u16, Option<(u8, u8)>),
}

/// One installed version of WoW
struct Version {
    folder: PathBuf,
    on: bool,
    link: Option<Arc<Link>>,
    problem: Option<String>, // why the connection could not be opened
}

#[derive(Default)]
struct State {
    settings: Settings,
    versions: Vec<Version>,
    searched: bool, // for WoW
    /// Of the running game: speed, sound, and what went wrong
    stats: Value,
    why: Option<&'static str>,
    newer: Option<String>, // version that waits for us
    german: bool,
}

pub struct App {
    paths: Paths,
    state: Mutex<State>,
    play: Mutex<Option<Play>>,
    starting: Mutex<()>,
    connecting: Mutex<()>,
    library: Mutex<Library>,
    changed: Box<dyn Fn() + Send + Sync>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// Reasons the emulator gives that the addon has words for
fn known(why: &str) -> &'static str {
    ["no_game", "no_emulator", "encrypted", "unreadable", "no_place_to_save", "disk", "no_state", "other_version", "damaged"]
        .into_iter().find(|known| *known == why).unwrap_or("crashed")
}

/// Lua has no empty values in tables, and the game may make something strange out of `null`.
fn without_nothing(data: Value) -> Value {
    match data {
        Value::Object(all) => all.into_iter().filter(|(_, value)| !value.is_null()).map(|(key, value)| (key, without_nothing(value))).collect(),
        Value::Array(all) => all.into_iter().map(without_nothing).collect(),
        other => other,
    }
}

impl App {
    /// `changed` is called when `view` has something new.
    pub fn new(paths: Paths, changed: impl Fn() + Send + Sync + 'static) -> Arc<App> {
        let state = State { settings: Settings::load(&paths.home), ..State::default() };
        Arc::new(App {
            paths, state: Mutex::new(state), play: Mutex::default(), starting: Mutex::default(), connecting: Mutex::default(), library: Mutex::default(), changed: Box::new(changed),
        })
    }

    // ------------------------------------------------------ Connection

    /// Finds all versions of WoW, puts the addon there and connects. The first time this takes some seconds.
    pub fn connect(self: &Arc<Self>) {
        self.connect_with(|_| Screen::default());
    }

    /// Opens what is missing and ends what is no longer wanted. `eyes` looks at the game in this folder.
    pub fn connect_with<E: Eye + 'static>(self: &Arc<Self>, eyes: impl Fn(&Path) -> E) {
        let _one = lock(&self.connecting);
        let settings = lock(&self.state).settings.clone();
        let mut found: Vec<PathBuf> = Vec::new();
        for folder in (self.paths.find)().into_iter().chain(settings.wow.iter().flat_map(|place| folder::versions(place))) {
            if !found.iter().any(|known| folder::key(known) == folder::key(&folder)) {
                found.push(folder);
            }
        }
        let mut missing = Vec::new();
        let old: Vec<_> = {
            let mut state = lock(&self.state);
            let mut old = std::mem::take(&mut state.versions);
            for folder in found {
                let on = settings.wants(&folder);
                let known = old.iter_mut().find(|known| known.folder == folder);
                let link = known.filter(|_| on).and_then(|known| known.link.take_if(|link| link.status() != Status::AddonMissing));
                if on && link.is_none() {
                    missing.push(folder.clone());
                }
                state.versions.push(Version { folder, on, link, problem: None });
            }
            state.searched = true;
            old
        };
        drop(old); // waits for their threads, so not in the lock
        (self.changed)();
        for folder in missing {
            let result = self.open(&folder, eyes(&folder));
            if let Some(version) = lock(&self.state).versions.iter_mut().find(|version| version.folder == folder) {
                match result {
                    Ok(link) => version.link = Some(Arc::new(link)),
                    Err(problem) => version.problem = Some(problem.to_string()),
                }
            }
            (self.changed)();
        }
    }

    fn links(&self) -> Vec<Arc<Link>> {
        lock(&self.state).versions.iter().filter_map(|version| version.link.clone()).collect()
    }

    /// Ends the connections and the game, before the app ends.
    pub fn disconnect(&self) {
        self.stop();
        let versions = std::mem::take(&mut lock(&self.state).versions);
        drop(versions);
    }

    fn open(self: &Arc<Self>, game: &Path, eye: impl Eye + 'static) -> io::Result<Link> {
        if self.paths.install {
            wow::install(game)?;
        }
        let data = wow::data(game);
        icons::setup(&data)?;
        let app = Arc::downgrade(self); // the link belongs to the app, not the other way round
        let config = Config::new(ID, ADDON, game).protocol(PROTOCOL).picture(picture::WIDTH, picture::HEIGHT);
        Link::with_eye(config, eye, move |ask| match app.upgrade() {
            Some(app) => app.answer(ask, &data),
            None => ask.fail("off"),
        })
    }

    /// Carries keys and orders from the game to the emulator, forever.
    pub fn run(self: &Arc<Self>) {
        let (mut seen, mut playing) = (Instant::now(), false);
        let mut player: Option<Arc<Link>> = None; // the WoW that has the running game. There can be two at the same time.
        let mut status = Vec::new();
        loop {
            std::thread::sleep(STEP);
            let links = self.links();
            let new: Vec<_> = links.iter().map(|link| link.status()).collect();
            if new != status {
                status = new;
                (self.changed)();
            }
            let own = |link: &Arc<Link>| player.as_ref().is_some_and(|player| Arc::ptr_eq(player, link));
            let (mut input, mut wanted, mut gone) = ((0, None), None, true);
            for link in &links {
                if let [flags, buttons, x, y] = link.state()[..] {
                    gone &= !own(link);
                    if flags & PLAY > 0 && (wanted.is_none() || own(link)) {
                        input = (buttons, (flags & PEN > 0).then_some((x.min(255) as u8, y.min(191) as u8)));
                        wanted = Some(link.clone());
                    }
                }
            }
            if wanted.is_some() {
                (player, seen, playing) = (wanted, Instant::now(), true);
            } else if !gone || seen.elapsed() > GRACE {
                (player, playing) = (None, false);
            }
            let events: Vec<_> = links.iter().flat_map(|link| link.events()).collect();
            for event in events {
                match event[..] {
                    [VOLUME, percent] => self.set_volume(percent as u32),
                    [COLOR, color] => {
                        let _ = self.change(|settings| settings.color = color);
                    }
                    [RESET] => {
                        if let Some(play) = lock(&self.play).as_ref() {
                            play.emulator.order(json!({"do": "reset"}));
                        }
                    }
                    _ => {}
                }
            }
            if let Some(play) = lock(&self.play).as_mut() {
                if play.running != Some(playing) {
                    play.running = Some(playing);
                    play.emulator.order(json!({"do": if playing { "resume" } else { "pause" }}));
                }
                if play.input != input {
                    play.input = input;
                    play.emulator.input(input.0, input.1);
                }
            }
        }
    }

    /// `data`: folder of the game that asks
    fn answer(self: &Arc<Self>, ask: Ask, data: &Path) {
        let result = match ask.name.as_str() {
            "list" => {
                lock(&self.state).german = ask.data["locale"] == "deDE";
                Ok(self.list(data, ask.data["console"].as_str()))
            }
            "alive" => Ok(self.alive()),
            "start" => self.start(ask.data["id"].as_str().unwrap_or_default()),
            "save" => self.order_and_wait("save", "saved"),
            "restore" => self.order_and_wait("restore", "restored"),
            "stop" => {
                self.stop();
                Ok(self.alive())
            }
            _ => Err("unknown"),
        };
        match result {
            Ok(data) => ask.done(&without_nothing(data)),
            Err(why) => ask.fail(why),
        }
    }

    fn alive(&self) -> Value {
        let playing = lock(&self.play).as_ref().map(|play| playing(&play.game));
        let state = lock(&self.state);
        let mut answer = playing.unwrap_or(json!({}));
        (answer["why"], answer["volume"]) = (json!(state.why), json!(state.settings.volume));
        answer
    }

    // ----------------------------------------------------------- Games

    fn games(&self) -> Vec<Game> {
        let mut places = lock(&self.state).settings.places.clone();
        places.push(self.paths.games.clone());
        lock(&self.library).games(&places, language())
    }

    /// `console`: only its games
    fn list(&self, data: &Path, console: Option<&str>) -> Value {
        const MOST: usize = 500; // must fit into one answer
        let mut games = self.games();
        let has: Vec<_> = CONSOLES.iter().map(|console| console.id).filter(|id| games.iter().any(|game| game.console.id == *id)).collect();
        games.retain(|game| console.is_none_or(|id| game.console.id == id));
        games.truncate(MOST);
        let played = lock(&self.state).settings.played.clone();
        // The sheets follow the titles, so they stay the same when something was played.
        let all: Vec<_> = games.iter().filter(|game| game.icon.is_some()).map(|game| game.icon.as_ref()).collect();
        let sheets = icons::show(data, &all).unwrap_or_default();
        let mut icons = 1..;
        let mut views: Vec<_> = games.iter()
            .map(|game| (played.get(&game.id).copied().unwrap_or(0), game.view(game.icon.as_ref().filter(|_| !sheets.is_empty()).and_then(|_| icons.next())))).collect();
        views.sort_by_key(|(played, _)| std::cmp::Reverse(*played)); // keeps the order of the titles
        let mut answer = self.alive();
        answer["games"] = views.into_iter().map(|(_, view)| view).collect();
        answer["icons"] = json!(sheets);
        answer["consoles"] = json!(has);
        answer["places"] = json!(lock(&self.state).settings.places.len());
        answer
    }

    /// Shows a picture in every WoW that is open.
    fn show(&self, console: &Console, width: usize, height: usize, dots: &[u8]) {
        let Some(picture) = picture::lay(console, width, height, dots) else { return };
        self.links().iter().filter(|link| runs(link)).for_each(|link| link.picture(&picture));
    }

    fn say(&self, console: &Console, text: &str) {
        let (width, height, dots) = notice::draw(console, text);
        self.show(console, width, height, &dots);
    }

    fn start(self: &Arc<Self>, id: &str) -> Result<Value, &'static str> {
        let _one = lock(&self.starting);
        let game = self.games().into_iter().find(|game| game.id == id).ok_or("unreadable")?;
        self.stop();
        let console = game.console;
        self.say(console, "...");
        let volume = {
            let mut state = lock(&self.state);
            (state.why, state.stats) = (None, Value::Null);
            state.settings.volume
        };
        let (send, answers) = mpsc::channel();
        let (app, own) = (Arc::downgrade(self), game.id.clone());
        let emulator = Emulator::start(&self.paths.emulator, &self.paths.cores, &game.path, &self.paths.home.join("saves"), volume, move |news| {
            let Some(app) = app.upgrade() else { return };
            match news {
                News::Picture(width, height, dots) => app.show(console, width, height, dots),
                News::Text(text) if text["is"] == "stats" => {
                    let silent = |stats: &Value| stats["sound"] == false;
                    let changed = {
                        let mut state = lock(&app.state);
                        let changed = silent(&state.stats) != silent(&text);
                        state.stats = text;
                        changed
                    };
                    if changed {
                        (app.changed)();
                    }
                }
                News::Text(text) if text["what"] == "card" => {
                    lock(&app.state).why = Some("disk");
                    (app.changed)();
                }
                News::Text(text) => {
                    let _ = send.send(text);
                }
                News::End => {
                    let _ = send.send(json!({"is": "ended"}));
                    app.ended(&own);
                }
            }
        }).map_err(|_| "no_emulator")?;
        let end = Instant::now() + LOADING;
        let state = loop {
            match answers.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(text) if text["is"] == "loaded" => break text["state"].clone(),
                Ok(text) if text["is"] == "failed" => return Err(known(text["why"].as_str().unwrap_or_default())),
                Ok(text) if text["is"] == "ended" => return Err("crashed"),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Err("slow"),
                Err(RecvTimeoutError::Disconnected) => return Err("crashed"),
            }
        };
        let mut answer = playing(&game);
        answer["state"] = state;
        *lock(&self.play) = Some(Play { game, emulator, answers, running: None, input: (0, None) });
        {
            let mut state = lock(&self.state);
            state.settings.played.insert(id.into(), now());
            let _ = state.settings.save(&self.paths.home);
        }
        (self.changed)();
        Ok(answer)
    }

    /// The emulator is gone although nobody has stopped it.
    fn ended(&self, id: &str) {
        let Some(play) = lock(&self.play).take_if(|play| play.game.id == id) else { return };
        let german = {
            let mut state = lock(&self.state);
            state.why = Some("crashed");
            state.german
        };
        self.say(play.game.console, if german { "Das Spiel ist abgestürzt.\n\nWähle es in der Liste neu aus." } else { "The game has crashed.\n\nChoose it from the list again." });
        (self.changed)();
    }

    /// Ends the running game. What it has saved stays.
    pub fn stop(&self) {
        let play = lock(&self.play).take(); // first out of the lock, then wait for its end
        if play.is_some() {
            drop(play);
            (self.changed)();
        }
    }

    fn order_and_wait(&self, order: &str, good: &str) -> Result<Value, &'static str> {
        let play = lock(&self.play);
        let play = play.as_ref().ok_or("nothing_runs")?;
        while play.answers.try_recv().is_ok() {}
        play.emulator.order(json!({"do": order}));
        let end = Instant::now() + SAVING;
        loop {
            match play.answers.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(text) if text["is"] == good => return Ok(json!(true)),
                Ok(text) if text["what"] == order => return Err(known(text["why"].as_str().unwrap_or_default())),
                Ok(text) if text["is"] == "ended" => return Err("crashed"),
                Ok(_) => {}
                Err(_) => return Err("slow"),
            }
        }
    }

    // ---------------------------------------------- Window and settings

    /// Everything the window shows
    pub fn view(&self) -> Value {
        let playing = lock(&self.play).as_ref().map(|play| play.game.name());
        let state = lock(&self.state);
        // Of several versions the one counts that is nearest to playing.
        const ORDER: [(Status, &str); 8] = [
            (Status::Connected, "connected"), (Status::AddonOld, "reload"), (Status::AppOld, "reload"), (Status::RestartNeeded, "restart"),
            (Status::NotVisible, "not_visible"), (Status::Minimized, "minimized"), (Status::AddonMissing, "addon_missing"), (Status::NoGame, "no_game"),
        ];
        let all: Vec<_> = state.versions.iter().filter_map(|version| Some(version.link.as_ref()?.status())).collect();
        let link = ORDER.iter().find(|(status, _)| all.contains(status)).map(|(_, name)| *name);
        let making = state.versions.iter().any(|version| version.on && version.link.is_none() && version.problem.is_none());
        let problem = state.versions.iter().find_map(|version| version.problem.clone());
        json!({
            "status": match link {
                Some(link) if link != "no_game" => link,
                _ if making || !state.searched => "preparing",
                _ if state.versions.is_empty() => "no_wow",
                None if problem.is_some() => "problem",
                None => "no_version",
                Some(link) => link,
            },
            "problem": problem,
            "versions": state.versions.iter().map(|version| json!({
                "folder": version.folder, "name": wow::name(&version.folder), "test": wow::is_test(&version.folder), "on": version.on, "problem": version.problem,
            })).collect::<Vec<_>>(),
            "places": state.settings.places, "volume": state.settings.volume,
            "tray": state.settings.tray, "accepted": state.settings.accepted, "updates": state.settings.updates,
            "color": state.settings.color, "newer": state.newer, "playing": playing, "why": state.why,
            "silent": playing.is_some() && state.stats["sound"] == false, "fps": state.stats["fps"], "gaps": state.stats["gaps"],
        })
    }

    /// How many games the user has
    pub fn count(&self) -> usize {
        let places = lock(&self.state).settings.places.clone();
        lock(&self.library).games(&places, language()).len()
    }

    /// Changes the settings and writes them down.
    fn change(&self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let result = {
            let mut state = lock(&self.state);
            change(&mut state.settings);
            state.settings.save(&self.paths.home)
        };
        (self.changed)();
        result
    }

    pub fn add_places(&self, places: Vec<PathBuf>) -> io::Result<()> {
        self.change(|settings| for place in places {
            if !settings.places.contains(&place) {
                settings.places.push(place);
            }
        })
    }

    pub fn remove_place(&self, place: &Path) -> io::Result<()> {
        self.change(|settings| settings.places.retain(|known| known != place))
    }

    pub fn set_volume(&self, percent: u32) {
        let percent = percent.min(100);
        if let Some(play) = lock(&self.play).as_ref() {
            play.emulator.order(json!({"do": "volume", "percent": percent}));
        }
        let _ = self.change(|settings| settings.volume = percent);
    }

    pub fn set_tray(&self, on: bool) -> io::Result<()> {
        self.change(|settings| settings.tray = on)
    }

    pub fn set_updates(&self, on: bool) -> io::Result<()> {
        self.change(|settings| settings.updates = on)
    }

    pub fn accept(&self) -> io::Result<()> {
        self.change(|settings| settings.accepted = true)
    }

    /// The user shows where WoW is. Call `connect` afterwards.
    pub fn choose_wow(&self, chosen: &Path) -> Result<(), &'static str> {
        let versions = folder::versions(chosen);
        let place = versions.first().ok_or("World of Warcraft is not in this folder.")?.clone();
        self.change(|settings| if !settings.wow.iter().any(|known| folder::versions(known).contains(&place)) {
            settings.wow.push(place);
        }).map_err(|_| "Saving didn't work.")
    }

    /// The user wants the device in this version of WoW, or no longer. Turned off, our files are removed from it.
    pub fn set_version(self: &Arc<Self>, folder: &Path, on: bool) -> Result<(), String> {
        self.set_version_with(folder, on, |_| Screen::default())
    }

    pub fn set_version_with<E: Eye + 'static>(self: &Arc<Self>, folder: &Path, on: bool, eyes: impl Fn(&Path) -> E) -> Result<(), String> {
        let link = lock(&self.state).versions.iter().find(|version| version.folder == folder).ok_or("This version is gone.")?.link.clone();
        if !on && link.is_some_and(|link| runs(&link)) {
            return Err(format!("Close {} first.", wow::name(folder)));
        }
        self.change(|settings| {
            settings.versions.insert(folder::key(folder), on);
        }).map_err(|problem| format!("Saving didn't work: {problem}"))?;
        self.connect_with(eyes);
        if !on && self.paths.install {
            wow::remove(folder).map_err(|problem| format!("Some files are left in {}: {problem}", wow::name(folder)))?;
        }
        Ok(())
    }

    // --------------------------------------------------------- Updates

    /// Asks for a newer version.
    pub fn look_for_update(&self, updates: &Updates) -> Result<(), String> {
        let newer = updates.look()?;
        lock(&self.state).newer = newer;
        (self.changed)();
        Ok(())
    }

    /// After a patch WoW has a new number, which the addon must name.
    fn follow_patches(&self) {
        if self.paths.install {
            let closed: Vec<_> = lock(&self.state).versions.iter().filter(|version| version.link.as_ref().is_some_and(|link| link.status() == Status::NoGame))
                .map(|version| version.folder.clone()).collect();
            closed.iter().for_each(|game| drop(wow::install(game)));
        }
    }

    /// WoW has the files of the addon open, and nobody wants to lose a running game.
    fn busy(&self) -> bool {
        lock(&self.play).is_some() || self.links().iter().any(|link| runs(link))
    }

    /// Installs the version that was found. If that works, the installer ends this app.
    pub fn update(&self, updates: &Updates, hidden: bool) -> Result<(), String> {
        let version = lock(&self.state).newer.clone().ok_or("This is the newest version.")?;
        if self.busy() {
            return Err("Close WoW first. The update also changes the addon.".into());
        }
        updates.install(&version, hidden)
    }

    /// Looks once a day and installs what is new when nobody plays, forever. `hidden`: is the window of the app closed?
    pub fn keep_updated(&self, updates: &Updates, hidden: impl Fn() -> bool) {
        let mut next = Instant::now();
        loop {
            if Instant::now() >= next {
                next += if self.look_for_update(updates).is_ok() { LOOK } else { RETRY };
            }
            std::thread::sleep(CALM);
            self.follow_patches();
            let ready = {
                let state = lock(&self.state);
                state.settings.updates && state.newer.is_some()
            };
            if ready && !self.busy() {
                let _ = self.update(updates, hidden()); // if it works, the installer ends us now
                lock(&self.state).newer = None; // the next look finds it again
                next = Instant::now() + RETRY;
            }
        }
    }

    /// Only for tests: as if the emulator crashed
    pub fn crash(&self) {
        if let Some(play) = lock(&self.play).as_ref() {
            play.emulator.kill();
        }
    }
}

/// What the addon must know about the running game. `wide` and `high`: size of the picture on a console with one screen
fn playing(game: &Game) -> Value {
    json!({"playing": game.id, "title": game.name(), "console": game.console.id, "wide": game.console.screen.map(|(wide, _)| wide), "high": game.console.screen.map(|(_, high)| high)})
}

/// Is this WoW open?
fn runs(link: &Link) -> bool {
    !matches!(link.status(), Status::NoGame | Status::AddonMissing)
}
